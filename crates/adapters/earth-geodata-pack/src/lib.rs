//! Tiles from a tileset packed into one file.
//!
//! A tileset is thousands of small files, which suits a folder on disk
//! and suits an object store badly: every tile is a request with its own
//! overhead, and uploading a region is thousands of uploads. A pack is
//! the same tileset as one file. Its table of contents says where each
//! tile lies, and a tile is read as one range of the file, which a disk,
//! a web server and an object store all serve.
//!
//! [`PackedTiles`] is a geodata adapter over a pack, through any storage
//! adapter. It stands where the tile store over a folder stands, and
//! nothing else changes.
//!
//! ```text
//! "OWPK"            4 bytes
//! version           1 byte (1)
//! contents length   8 bytes, little-endian
//! contents          count, then for each file in path order:
//!                     path, offset from the end of the contents, length
//! files             end to end, in path order
//! ```

use ow_port_geodata::{
    GeodataCapabilities, GeodataError, GeodataPort, IndexResponse, TileAddress, TileRequestId,
    TileResponse,
};
use ow_port_storage::{StorageError, StoragePort, StorageRequestId, is_safe_path};
use ow_tile_store::{index_path, tile_path};
use ow_wire::{ByteReader, ByteWriter};
use std::collections::BTreeMap;

/// The extension of a pack file.
pub const PACK_EXTENSION: &str = "owpk";
/// The bytes a pack begins with.
const MAGIC: [u8; 4] = *b"OWPK";
/// The version of the layout written.
const VERSION: u8 = 1;
/// The bytes before the contents: the magic, the version and a length.
const HEAD_BYTES: u64 = 13;
/// The longest table of contents accepted, in bytes (64 MiB: millions of
/// tiles).
const MAX_CONTENTS_BYTES: u64 = 64 * 1024 * 1024;
/// How many reads are in flight at once unless set otherwise.
const DEFAULT_MAX_READS: usize = 8;

/// The bytes a pack starts with, for files of the given paths and
/// lengths in bytes: the head and the table of contents. The files
/// themselves follow end to end, in the order of [`pack_order`].
///
/// Fails when a path could leave the store or is given twice.
pub fn pack_start(files: &[(String, u64)]) -> Result<Vec<u8>, String> {
    let ordered = pack_order(files);
    let mut contents = ByteWriter::new();
    contents.varint(ordered.len() as u64);
    let mut offset = 0u64;
    let mut before: Option<&str> = None;
    for (path, length) in ordered {
        if !is_safe_path(path) {
            return Err(format!("{path}: not a path a pack may hold"));
        }
        if before == Some(path.as_str()) {
            return Err(format!("{path}: given twice"));
        }
        before = Some(path);
        contents.string(path);
        contents.u64(offset);
        contents.u64(*length);
        offset = offset
            .checked_add(*length)
            .ok_or_else(|| "the files are too large to pack".to_owned())?;
    }
    let contents = contents.into_bytes();
    if contents.len() as u64 > MAX_CONTENTS_BYTES {
        return Err(format!(
            "the table of contents would be {} bytes; the most is {MAX_CONTENTS_BYTES}",
            contents.len()
        ));
    }
    let mut start = ByteWriter::new();
    for byte in MAGIC {
        start.u8(byte);
    }
    start.u8(VERSION);
    start.u64(contents.len() as u64);
    let mut start = start.into_bytes();
    start.extend_from_slice(&contents);
    Ok(start)
}

/// The order files are laid in a pack: by path.
pub fn pack_order(files: &[(String, u64)]) -> Vec<&(String, u64)> {
    let mut ordered: Vec<&(String, u64)> = files.iter().collect();
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    ordered
}

/// A whole pack in memory, for small tilesets and tests.
pub fn pack(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let sizes: Vec<(String, u64)> = files
        .iter()
        .map(|(path, bytes)| (path.clone(), bytes.len() as u64))
        .collect();
    let mut packed = pack_start(&sizes)?;
    let mut ordered: Vec<&(String, Vec<u8>)> = files.iter().collect();
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, bytes) in ordered {
        packed.extend_from_slice(bytes);
    }
    Ok(packed)
}

/// Splits the location of a tileset into where its store is and the
/// name of its pack file, when the location names a pack: a path or a
/// web address ending in `.owpk`. A folder of tiles gives `None`.
pub fn pack_location(location: &str) -> Option<(&str, &str)> {
    let suffix = format!(".{PACK_EXTENSION}");
    if !location.ends_with(&suffix) {
        return None;
    }
    Some(match location.rsplit_once('/') {
        Some((store, file)) if !store.is_empty() => (store, file),
        Some((_, file)) => ("/", file),
        None => (".", location),
    })
}

/// The tile source for a location: a pack when the location names one,
/// otherwise a folder of tiles. `store` makes the storage adapter for a
/// folder or web address, so the same choice serves a disk and a browser.
pub fn open_tiles(
    location: &str,
    store: impl FnOnce(&str) -> Box<dyn StoragePort>,
) -> Box<dyn GeodataPort> {
    match pack_location(location) {
        Some((folder, file)) => Box::new(PackedTiles::open(store(folder), file)),
        None => Box::new(ow_tile_store::TileStore::new(store(location))),
    }
}

/// Where each file lies: its offset in the pack and its length, in bytes.
type Contents = BTreeMap<String, (u64, u64)>;

/// Reads the length of the table of contents from a pack's head.
fn read_head(head: &[u8]) -> Result<u64, String> {
    let mut r = ByteReader::new(head);
    let bad = |_| "the file is too short to be a pack".to_owned();
    for expected in MAGIC {
        if r.u8().map_err(bad)? != expected {
            return Err("the file is not a tile pack".to_owned());
        }
    }
    let version = r.u8().map_err(bad)?;
    if version != VERSION {
        return Err(format!(
            "the pack is version {version}; this reads version {VERSION}"
        ));
    }
    let length = r.u64().map_err(bad)?;
    if length > MAX_CONTENTS_BYTES {
        return Err(format!(
            "the pack's table of contents claims {length} bytes"
        ));
    }
    Ok(length)
}

/// Reads a table of contents. `files_at` is where the files begin.
fn read_contents(bytes: &[u8], files_at: u64) -> Result<Contents, String> {
    let bad =
        |error: ow_wire::WireError| format!("the pack's table of contents is damaged: {error}");
    let mut r = ByteReader::new(bytes);
    // A path, an offset and a length are at least 17 bytes.
    let count = r.count(17).map_err(bad)?;
    let mut contents = Contents::new();
    for _ in 0..count {
        let path = r.string().map_err(bad)?.to_owned();
        let offset = r.u64().map_err(bad)?;
        let length = r.u64().map_err(bad)?;
        let at = files_at
            .checked_add(offset)
            .filter(|at| at.checked_add(length).is_some())
            .ok_or_else(|| format!("{path}: lies past the end of any file"))?;
        contents.insert(path, (at, length));
    }
    Ok(contents)
}

/// What a request is for.
#[derive(Debug, Clone)]
enum Wanted {
    Tile(TileAddress),
    Index { layer: String, state: String },
}

impl Wanted {
    fn path(&self) -> String {
        match self {
            Self::Tile(address) => tile_path(address),
            Self::Index { layer, state } => index_path(layer, state),
        }
    }
}

/// A request that has not been handed to the storage adapter yet.
struct Waiting {
    id: TileRequestId,
    wanted: Wanted,
    priority: f32,
}

/// How far opening the pack has got.
enum Opening {
    /// The head has been asked for.
    Head(StorageRequestId),
    /// The table of contents has been asked for.
    Listing(StorageRequestId),
    /// The whole pack has been asked for, from a store that cannot read
    /// ranges.
    Whole(StorageRequestId),
    /// Tiles can be read.
    Open(Contents),
    /// The whole pack is held in memory.
    Held(Contents, Vec<u8>),
    /// The pack cannot be read.
    Failed(String),
}

/// A geodata adapter over one pack file in a storage adapter.
pub struct PackedTiles {
    storage: Box<dyn StoragePort>,
    file: String,
    opening: Opening,
    max_reads: usize,
    next_id: u64,
    waiting: Vec<Waiting>,
    reading: BTreeMap<StorageRequestId, (TileRequestId, Wanted, u64)>,
    tiles: Vec<TileResponse>,
    indexes: Vec<IndexResponse>,
}

impl PackedTiles {
    /// A tile source reading the pack `file` from `storage`. Opening
    /// starts at once; tiles asked for meanwhile wait for it. A store
    /// that cannot read ranges is asked for the whole pack once, which
    /// is then held in memory.
    pub fn open(mut storage: Box<dyn StoragePort>, file: &str) -> Self {
        let opening = if !is_safe_path(file) {
            Opening::Failed(format!("{file}: not a path a store may be asked for"))
        } else if storage.capabilities().range_reads {
            Opening::Head(storage.read_range(file, 0, HEAD_BYTES))
        } else {
            Opening::Whole(storage.read(file))
        };
        Self {
            storage,
            file: file.to_owned(),
            opening,
            max_reads: DEFAULT_MAX_READS,
            next_id: 0,
            waiting: Vec::new(),
            reading: BTreeMap::new(),
            tiles: Vec::new(),
            indexes: Vec::new(),
        }
    }

    /// Sets how many reads may be in flight at once; at least one.
    #[must_use]
    pub fn with_max_reads(mut self, max_reads: usize) -> Self {
        self.max_reads = max_reads.max(1);
        self
    }

    /// How many files the pack holds, once it is open.
    pub fn file_count(&self) -> Option<usize> {
        match &self.opening {
            Opening::Open(contents) | Opening::Held(contents, _) => Some(contents.len()),
            _ => None,
        }
    }

    fn enqueue(&mut self, wanted: Wanted, priority: f32) -> TileRequestId {
        self.next_id += 1;
        let id = TileRequestId(self.next_id);
        self.waiting.push(Waiting {
            id,
            wanted,
            priority,
        });
        id
    }

    fn finish(&mut self, id: TileRequestId, wanted: Wanted, result: Result<Vec<u8>, GeodataError>) {
        match wanted {
            Wanted::Tile(address) => self.tiles.push(TileResponse {
                id,
                address,
                result,
            }),
            Wanted::Index { layer, state } => self.indexes.push(IndexResponse {
                id,
                layer,
                state,
                result,
            }),
        }
    }

    /// Takes one answer from the store while the pack is being opened.
    fn open_with(&mut self, id: StorageRequestId, result: Result<Vec<u8>, StorageError>) {
        let describe = |error: StorageError| format!("{}: {error}", self.file);
        let next = match &self.opening {
            Opening::Head(asked) if *asked == id => {
                match result.map_err(describe).and_then(|head| read_head(&head)) {
                    Ok(length) => {
                        Opening::Listing(self.storage.read_range(&self.file, HEAD_BYTES, length))
                    }
                    Err(why) => Opening::Failed(why),
                }
            }
            Opening::Listing(asked) if *asked == id => {
                match result
                    .map_err(describe)
                    .and_then(|listing| read_contents(&listing, HEAD_BYTES + listing.len() as u64))
                {
                    Ok(contents) => Opening::Open(contents),
                    Err(why) => Opening::Failed(why),
                }
            }
            Opening::Whole(asked) if *asked == id => {
                let opened = result.map_err(describe).and_then(|whole| {
                    let length = read_head(whole.get(..HEAD_BYTES as usize).unwrap_or(&whole))?;
                    let files_at = HEAD_BYTES + length;
                    let listing = usize::try_from(files_at)
                        .ok()
                        .and_then(|end| whole.get(HEAD_BYTES as usize..end))
                        .ok_or("the pack ends inside its table of contents")?;
                    Ok((read_contents(listing, files_at)?, whole))
                });
                match opened {
                    Ok((contents, whole)) => Opening::Held(contents, whole),
                    Err(why) => Opening::Failed(why),
                }
            }
            _ => return,
        };
        self.opening = next;
    }

    /// Collects finished reads and starts waiting ones, most urgent first.
    fn pump(&mut self) {
        for response in self.storage.poll() {
            if let Some((id, wanted, length)) = self.reading.remove(&response.id) {
                let result = match response.result {
                    Ok(bytes) if bytes.len() as u64 == length => Ok(bytes),
                    Ok(bytes) => Err(GeodataError::SourceFailed(format!(
                        "{}: asked for {length} bytes of {} and was given {}",
                        self.file,
                        wanted.path(),
                        bytes.len()
                    ))),
                    Err(error) => Err(GeodataError::SourceFailed(error.to_string())),
                };
                self.finish(id, wanted, result);
            } else {
                self.open_with(response.id, response.result);
            }
        }
        loop {
            let room = self.reading.len() < self.max_reads;
            let ready = match &self.opening {
                Opening::Open(_) => room,
                Opening::Held(..) | Opening::Failed(_) => true,
                Opening::Head(_) | Opening::Listing(_) | Opening::Whole(_) => false,
            };
            if !ready {
                break;
            }
            let most_urgent = self
                .waiting
                .iter()
                .enumerate()
                .max_by(|a, b| {
                    a.1.priority
                        .total_cmp(&b.1.priority)
                        .then(b.1.id.cmp(&a.1.id))
                })
                .map(|(position, _)| position);
            let Some(position) = most_urgent else { break };
            let request = self.waiting.swap_remove(position);
            let path = request.wanted.path();
            match &self.opening {
                Opening::Failed(why) => {
                    let failed = Err(GeodataError::SourceFailed(why.clone()));
                    self.finish(request.id, request.wanted, failed);
                }
                Opening::Open(contents) => match contents.get(&path).copied() {
                    None => self.finish(request.id, request.wanted, Err(GeodataError::NoSuchTile)),
                    Some((_, 0)) => self.finish(request.id, request.wanted, Ok(Vec::new())),
                    Some((at, length)) => {
                        let read = self.storage.read_range(&self.file, at, length);
                        self.reading
                            .insert(read, (request.id, request.wanted, length));
                    }
                },
                Opening::Held(contents, whole) => {
                    let result = match contents.get(&path).copied() {
                        None => Err(GeodataError::NoSuchTile),
                        Some((at, length)) => usize::try_from(at)
                            .ok()
                            .zip(usize::try_from(length).ok())
                            .and_then(|(at, length)| whole.get(at..at.checked_add(length)?))
                            .map(<[u8]>::to_vec)
                            .ok_or_else(|| {
                                GeodataError::SourceFailed(format!(
                                    "{}: {path} lies past the end of the pack",
                                    self.file
                                ))
                            }),
                    };
                    self.finish(request.id, request.wanted, result);
                }
                Opening::Head(_) | Opening::Listing(_) | Opening::Whole(_) => break,
            }
        }
    }

    fn is_opening(&self) -> bool {
        matches!(
            self.opening,
            Opening::Head(_) | Opening::Listing(_) | Opening::Whole(_)
        )
    }
}

impl GeodataPort for PackedTiles {
    fn capabilities(&self) -> GeodataCapabilities {
        GeodataCapabilities {
            adapter_name: format!(
                "tile pack {} over {}",
                self.file,
                self.storage.capabilities().adapter_name
            ),
            // The credit for a tileset is carried in its index.
            attribution: String::new(),
            layers: Vec::new(),
            states: Vec::new(),
            max_level: 0,
        }
    }

    fn request_index(&mut self, layer: &str, state: &str) -> TileRequestId {
        // Nothing can be drawn before the index, so it goes first.
        self.enqueue(
            Wanted::Index {
                layer: layer.to_owned(),
                state: state.to_owned(),
            },
            f32::INFINITY,
        )
    }

    fn poll_indexes(&mut self) -> Vec<IndexResponse> {
        self.pump();
        std::mem::take(&mut self.indexes)
    }

    fn request(&mut self, address: TileAddress, priority: f32) -> TileRequestId {
        self.enqueue(Wanted::Tile(address), priority)
    }

    fn reprioritize(&mut self, id: TileRequestId, priority: f32) {
        if let Some(request) = self.waiting.iter_mut().find(|request| request.id == id) {
            request.priority = priority;
        }
    }

    fn cancel(&mut self, id: TileRequestId) {
        self.waiting.retain(|request| request.id != id);
        let read = self
            .reading
            .iter()
            .find(|(_, (request, _, _))| *request == id)
            .map(|(read, _)| *read);
        if let Some(read) = read {
            self.storage.cancel(read);
            self.reading.remove(&read);
        }
        self.tiles.retain(|response| response.id != id);
        self.indexes.retain(|response| response.id != id);
    }

    fn poll(&mut self) -> Vec<TileResponse> {
        self.pump();
        std::mem::take(&mut self.tiles)
    }

    fn settle(&mut self) {
        loop {
            self.pump();
            if !self.is_opening() && self.waiting.is_empty() && self.reading.is_empty() {
                break;
            }
            let before = (self.is_opening(), self.waiting.len(), self.reading.len());
            self.storage.settle();
            self.pump();
            if (self.is_opening(), self.waiting.len(), self.reading.len()) == before {
                // The store cannot wait: leave the rest to later polls.
                break;
            }
        }
        // Reads finish in any order; the answers go out in the order asked.
        self.tiles.sort_by_key(|response| response.id);
        self.indexes.sort_by_key(|response| response.id);
    }

    fn pending(&self) -> usize {
        self.waiting.len() + self.reading.len() + self.tiles.len() + self.indexes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_conformance::check_geodata;
    use ow_null::MemoryStorage;
    use ow_port_storage::{StorageCapabilities, StorageResponse};

    fn address(level: u8, x: u32, y: u32) -> TileAddress {
        TileAddress {
            layer: "terrain".to_owned(),
            state: "base".to_owned(),
            level,
            x,
            y,
        }
    }

    fn files() -> Vec<(String, Vec<u8>)> {
        vec![
            (tile_path(&address(2, 1, 3)), vec![2, 1, 3, 9]),
            (index_path("terrain", "base"), b"index".to_vec()),
            (tile_path(&address(0, 0, 0)), vec![7; 300]),
            (tile_path(&address(1, 0, 1)), Vec::new()),
        ]
    }

    fn packed() -> PackedTiles {
        let storage =
            MemoryStorage::with_blobs([("region.owpk".to_owned(), pack(&files()).unwrap())]);
        PackedTiles::open(Box::new(storage), "region.owpk")
    }

    /// A store that will not read ranges, as a plain web server may not.
    struct WholeOnly(MemoryStorage);

    impl StoragePort for WholeOnly {
        fn capabilities(&self) -> StorageCapabilities {
            StorageCapabilities {
                range_reads: false,
                ..self.0.capabilities()
            }
        }
        fn read(&mut self, path: &str) -> StorageRequestId {
            self.0.read(path)
        }
        fn read_range(&mut self, path: &str, _offset: u64, _length: u64) -> StorageRequestId {
            // Asked for a part, it gives the whole.
            self.0.read(path)
        }
        fn write(&mut self, path: &str, bytes: Vec<u8>) -> StorageRequestId {
            self.0.write(path, bytes)
        }
        fn cancel(&mut self, id: StorageRequestId) {
            self.0.cancel(id);
        }
        fn poll(&mut self) -> Vec<StorageResponse> {
            self.0.poll()
        }
    }

    fn read_everything(tiles: &mut PackedTiles) {
        let index = tiles.request_index("terrain", "base");
        let big = tiles.request(address(0, 0, 0), 1.0);
        let small = tiles.request(address(2, 1, 3), 5.0);
        let empty = tiles.request(address(1, 0, 1), 2.0);
        let missing = tiles.request(address(9, 9, 9), 3.0);
        tiles.settle();
        let indexes = tiles.poll_indexes();
        assert_eq!(indexes.len(), 1);
        assert_eq!(indexes[0].id, index);
        assert_eq!(indexes[0].result.as_deref(), Ok(b"index".as_slice()));
        let answers = tiles.poll();
        let of = |id| {
            answers
                .iter()
                .find(|answer| answer.id == id)
                .map(|answer| answer.result.clone())
        };
        assert_eq!(of(big), Some(Ok(vec![7; 300])));
        assert_eq!(of(small), Some(Ok(vec![2, 1, 3, 9])));
        assert_eq!(of(empty), Some(Ok(Vec::new())));
        assert_eq!(of(missing), Some(Err(GeodataError::NoSuchTile)));
        assert_eq!(tiles.pending(), 0);
        assert_eq!(tiles.file_count(), Some(4));
    }

    #[test]
    fn a_location_ending_in_the_extension_names_a_pack() {
        assert_eq!(pack_location("data/tiles"), None);
        assert_eq!(pack_location("data/la.owpk"), Some(("data", "la.owpk")));
        assert_eq!(pack_location("la.owpk"), Some((".", "la.owpk")));
        assert_eq!(pack_location("/la.owpk"), Some(("/", "la.owpk")));
        assert_eq!(
            pack_location("https://example.org/tiles/la.owpk"),
            Some(("https://example.org/tiles", "la.owpk"))
        );
        let mut asked = Vec::new();
        let tiles = open_tiles("packs/region.owpk", |folder| {
            asked.push(folder.to_owned());
            Box::new(MemoryStorage::new())
        });
        assert!(
            tiles
                .capabilities()
                .adapter_name
                .starts_with("tile pack region.owpk")
        );
        let folder = open_tiles("data/tiles", |folder| {
            asked.push(folder.to_owned());
            Box::new(MemoryStorage::new())
        });
        assert!(folder.capabilities().adapter_name.starts_with("tile store"));
        assert_eq!(asked, ["packs", "data/tiles"]);
    }

    #[test]
    fn a_pack_passes_the_geodata_conformance_checks() {
        check_geodata(&mut packed()).into_result().unwrap();
    }

    #[test]
    fn tiles_and_indexes_are_read_back_as_they_were_packed() {
        read_everything(&mut packed());
    }

    #[test]
    fn a_store_without_ranges_is_read_whole_once() {
        let storage =
            MemoryStorage::with_blobs([("region.owpk".to_owned(), pack(&files()).unwrap())]);
        let mut tiles = PackedTiles::open(Box::new(WholeOnly(storage)), "region.owpk");
        read_everything(&mut tiles);
    }

    #[test]
    fn a_file_that_is_not_a_pack_fails_every_request_with_the_reason() {
        for (bytes, reason) in [
            (b"not a pack at all".to_vec(), "not a tile pack"),
            (b"OW".to_vec(), "too short"),
            (b"OWPK\x02\0\0\0\0\0\0\0\0".to_vec(), "version 2"),
        ] {
            let storage = MemoryStorage::with_blobs([("region.owpk".to_owned(), bytes)]);
            let mut tiles = PackedTiles::open(Box::new(storage), "region.owpk");
            let id = tiles.request(address(0, 0, 0), 1.0);
            tiles.settle();
            let answers = tiles.poll();
            assert_eq!(answers.len(), 1);
            assert_eq!(answers[0].id, id);
            let Err(GeodataError::SourceFailed(why)) = &answers[0].result else {
                panic!("{:?}", answers[0].result);
            };
            assert!(why.contains(reason), "{why}");
        }
        let mut gone = PackedTiles::open(Box::new(MemoryStorage::new()), "missing.owpk");
        gone.request(address(0, 0, 0), 1.0);
        gone.settle();
        assert!(matches!(
            gone.poll()[0].result,
            Err(GeodataError::SourceFailed(_))
        ));
        let mut unsafe_path = PackedTiles::open(Box::new(MemoryStorage::new()), "../x.owpk");
        unsafe_path.request(address(0, 0, 0), 1.0);
        unsafe_path.settle();
        assert_eq!(unsafe_path.poll().len(), 1);
    }

    #[test]
    fn packing_refuses_unsafe_and_repeated_paths_and_orders_by_path() {
        assert!(pack_start(&[("../a".to_owned(), 1)]).is_err());
        assert!(pack_start(&[("a".to_owned(), 1), ("a".to_owned(), 2)]).is_err());
        let files = [("b".to_owned(), 2), ("a".to_owned(), 1)];
        let order: Vec<&str> = pack_order(&files)
            .iter()
            .map(|(path, _)| path.as_str())
            .collect();
        assert_eq!(order, ["a", "b"]);
        let start = pack_start(&files).unwrap();
        let length = read_head(&start).unwrap();
        let contents = read_contents(&start[HEAD_BYTES as usize..], HEAD_BYTES + length).unwrap();
        assert_eq!(contents["a"], (HEAD_BYTES + length, 1));
        assert_eq!(contents["b"], (HEAD_BYTES + length + 1, 2));
    }

    #[test]
    fn the_most_urgent_tile_is_read_first_and_a_cancelled_one_never() {
        let mut tiles = packed().with_max_reads(1);
        let low = tiles.request(address(0, 0, 0), 1.0);
        let high = tiles.request(address(2, 1, 3), 1.0);
        let dropped = tiles.request(address(1, 0, 1), 9.0);
        tiles.reprioritize(high, 50.0);
        tiles.cancel(dropped);
        let mut order = Vec::new();
        for _ in 0..20 {
            order.extend(tiles.poll().into_iter().map(|answer| answer.id));
        }
        assert_eq!(order, [high, low]);
    }
}
