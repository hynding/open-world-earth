//! Finding tiles in a PMTiles file, version 3: a whole web map in one file, with
//! lists of where each tile of it is.

use crate::{malformed, too_large};
use flate2::read::GzDecoder;
use ow_port_import::SourceFiles;
use ow_port_models::ModelError;
use std::io::Read;

/// How long the head of a file is, in bytes.
const HEAD_BYTES: usize = 127;
/// The longest list of tiles and the longest tile, as they are in the file and
/// once unpacked, in bytes.
const MOST_PACKED_BYTES: u64 = 16 * 1024 * 1024;
const MOST_BYTES: u64 = 64 * 1024 * 1024;
/// How many lists may lead to each other, and how many tiles one may have.
const DEEPEST: usize = 4;
const MOST_LISTED: u64 = 4_000_000;
/// The finest level of tiles there can be.
const FINEST: u8 = 26;

/// A tile of a web map: its level, and how many tiles are west and north of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tile {
    pub(crate) level: u8,
    pub(crate) x: u32,
    pub(crate) y: u32,
}

impl Tile {
    /// Its place in the order of the file: along a curve that fills each level,
    /// with the coarser levels before.
    pub(crate) fn number(self) -> u64 {
        let before = ((1_u64 << (2 * u32::from(self.level))) - 1) / 3;
        let (mut x, mut y) = (u64::from(self.x), u64::from(self.y));
        let mut number = 0;
        let mut side = (1_u64 << self.level) / 2;
        while side > 0 {
            let right = u64::from(x & side > 0);
            let down = u64::from(y & side > 0);
            number += side * side * ((3 * right) ^ down);
            if down == 0 {
                if right == 1 {
                    let most = (1_u64 << self.level) - 1;
                    x = most - x;
                    y = most - y;
                }
                std::mem::swap(&mut x, &mut y);
            }
            side /= 2;
        }
        before + number
    }
}

/// A file of tiles.
pub(crate) struct Archive<'a> {
    files: &'a dyn SourceFiles,
    name: &'a str,
    root: (u64, u64),
    leaves: u64,
    tiles: u64,
    about: (u64, u64),
    lists_packed: bool,
    tiles_packed: bool,
    pub(crate) finest: u8,
    /// How far the map goes: west, south, east and north, in degrees.
    pub(crate) ends: [f64; 4],
}

/// One line of a list: the first tile it speaks of, how many, and where they
/// are. It speaks of no tile where it leads to another list.
#[derive(Debug, Clone, Copy, Default)]
struct Line {
    tile: u64,
    count: u64,
    from: u64,
    long: u64,
}

/// Whole numbers in as few bytes as each needs.
struct Numbers<'a>(&'a [u8]);

impl Numbers<'_> {
    fn next(&mut self) -> Result<u64, ModelError> {
        let wrong = || malformed("a list of its tiles is spoiled");
        let mut number = 0;
        for shift in (0..64).step_by(7) {
            let (byte, rest) = self.0.split_first().ok_or_else(wrong)?;
            self.0 = rest;
            number |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(number);
            }
        }
        Err(wrong())
    }
}

impl<'a> Archive<'a> {
    pub(crate) fn open(files: &'a dyn SourceFiles, name: &'a str) -> Result<Self, ModelError> {
        let head = files.read(name, 0, HEAD_BYTES)?;
        if head.len() < HEAD_BYTES || !head.starts_with(b"PMTiles\x03") {
            return Err(malformed("it is no PMTiles file of version 3"));
        }
        let number = |at: usize| {
            let bytes = head.get(at..at + 8).and_then(|it| it.try_into().ok());
            bytes.map_or(0, u64::from_le_bytes)
        };
        let degrees = |at: usize| {
            let bytes = head.get(at..at + 4).and_then(|it| it.try_into().ok());
            f64::from(bytes.map_or(0, i32::from_le_bytes)) * 1e-7
        };
        let byte = |at: usize| head.get(at).copied().unwrap_or(0);
        let is_packed = |at: usize| match byte(at) {
            1 => Ok(false),
            2 => Ok(true),
            _ => Err(ModelError::Unsupported(
                "PMTiles files that are packed with anything but gzip".to_owned(),
            )),
        };
        if byte(99) != 1 {
            return Err(ModelError::Unsupported(
                "PMTiles files of pictures: only vector tiles have buildings".to_owned(),
            ));
        }
        Ok(Self {
            files,
            name,
            root: (number(8), number(16)),
            about: (number(24), number(32)),
            leaves: number(40),
            tiles: number(56),
            lists_packed: is_packed(97)?,
            tiles_packed: is_packed(98)?,
            finest: byte(101).min(FINEST),
            ends: [102, 106, 110, 114].map(degrees),
        })
    }

    fn bytes(&self, from: u64, long: u64, is_packed: bool) -> Result<Vec<u8>, ModelError> {
        if long > MOST_PACKED_BYTES {
            return Err(too_large(format!("a part of it is {long} bytes")));
        }
        let bytes = self.files.read(self.name, from, long as usize)?;
        if bytes.len() as u64 != long {
            return Err(malformed("the file is cut short"));
        }
        if !is_packed {
            return Ok(bytes);
        }
        let mut unpacked = Vec::new();
        GzDecoder::new(bytes.as_slice())
            .take(MOST_BYTES + 1)
            .read_to_end(&mut unpacked)
            .map_err(|error| malformed(format!("a part of it does not unpack: {error}")))?;
        if unpacked.len() as u64 > MOST_BYTES {
            return Err(too_large("a part of it unpacks to too much"));
        }
        Ok(unpacked)
    }

    /// What the file says of itself, as JSON.
    pub(crate) fn about(&self) -> Result<Vec<u8>, ModelError> {
        self.bytes(self.about.0, self.about.1, self.lists_packed)
    }

    /// The line of a list that speaks of a tile, or the last before it.
    fn line(&self, from: u64, long: u64, tile: u64) -> Result<Option<Line>, ModelError> {
        let bytes = self.bytes(from, long, self.lists_packed)?;
        let mut numbers = Numbers(&bytes);
        let count = numbers.next()?;
        // Every line takes four numbers of a byte at least.
        if count > MOST_LISTED || count > bytes.len() as u64 {
            return Err(too_large("too many tiles in a list"));
        }
        let wrong = || malformed("a list of its tiles is spoiled");
        let mut lines = vec![Line::default(); count as usize];
        let mut last = 0_u64;
        for line in &mut lines {
            last = last.checked_add(numbers.next()?).ok_or_else(wrong)?;
            line.tile = last;
        }
        for line in &mut lines {
            line.count = numbers.next()?;
        }
        for line in &mut lines {
            line.long = numbers.next()?;
        }
        let mut after = None;
        for line in &mut lines {
            line.from = match (numbers.next()?, after) {
                // It is right behind the one before.
                (0, Some(after)) => after,
                (0, None) => return Err(wrong()),
                (from, _) => from - 1,
            };
            after = Some(line.from.checked_add(line.long).ok_or_else(wrong)?);
        }
        let place = lines.partition_point(|line| line.tile <= tile);
        Ok(place.checked_sub(1).and_then(|it| lines.get(it)).copied())
    }

    /// The bytes of a tile, or nothing where the file has none there.
    pub(crate) fn tile(&self, tile: Tile) -> Result<Option<Vec<u8>>, ModelError> {
        let number = tile.number();
        let (mut from, mut long) = self.root;
        for _ in 0..DEEPEST {
            let Some(line) = self.line(from, long, number)? else {
                return Ok(None);
            };
            let after = |start: u64| {
                let at = start.checked_add(line.from);
                at.ok_or_else(|| malformed("a list of its tiles is spoiled"))
            };
            if line.count > 0 {
                if number - line.tile >= line.count {
                    return Ok(None);
                }
                let bytes = self.bytes(after(self.tiles)?, line.long, self.tiles_packed)?;
                return Ok(Some(bytes));
            }
            (from, long) = (after(self.leaves)?, line.long);
        }
        Err(malformed("the lists of its tiles lead to each other"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_in_the_order_of_the_curve() {
        // From the description of the format.
        for (level, x, y, number) in [
            (0, 0, 0, 0),
            (1, 0, 0, 1),
            (1, 0, 1, 2),
            (1, 1, 1, 3),
            (1, 1, 0, 4),
            (2, 0, 0, 5),
            (12, 3423, 1763, 19_078_479),
        ] {
            assert_eq!(Tile { level, x, y }.number(), number, "{level}/{x}/{y}");
        }
    }
}
