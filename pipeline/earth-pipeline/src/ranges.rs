//! Reading parts of a large file on a web server.
//!
//! Open map tables are a gigabyte or more each, and a region needs a few
//! megabytes of one. The file is treated as fixed-size blocks; a block is
//! fetched with a range request the first time any byte of it is wanted and
//! kept in the cache folder, so a build can be repeated without the network.

use crate::fetch::answer;
use earth_table_parquet::ByteRanges;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The size of one cached block, in bytes.
const BLOCK_BYTES: u64 = 4 << 20;

/// A file on a web server that answers range requests, read block by block
/// through a cache folder.
#[derive(Debug)]
pub struct HttpRanges {
    url: String,
    folder: PathBuf,
    length: u64,
}

fn curl(arguments: &[&str]) -> Result<Vec<u8>, String> {
    answer(arguments)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("{}: there is no such file", arguments.last().unwrap_or(&"")))
}

impl HttpRanges {
    /// Opens `url`, keeping what is read in `folder`. Asks the server for
    /// the file's length unless the folder already records it.
    pub fn open(url: &str, folder: &Path) -> Result<Self, String> {
        fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
        let length_file = folder.join("length.txt");
        let known = fs::read_to_string(&length_file)
            .ok()
            .and_then(|text| text.trim().parse::<u64>().ok());
        let length = match known {
            Some(length) => length,
            None => {
                let headers = curl(&["--head", url])?;
                let length = String::from_utf8_lossy(&headers)
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .filter(|(name, _)| name.trim().eq_ignore_ascii_case("content-length"))
                    .filter_map(|(_, value)| value.trim().parse::<u64>().ok())
                    .next_back()
                    .ok_or_else(|| format!("{url}: the server did not say how long the file is"))?;
                fs::write(&length_file, length.to_string())
                    .map_err(|error| format!("{}: {error}", length_file.display()))?;
                length
            }
        };
        Ok(Self {
            url: url.to_owned(),
            folder: folder.to_owned(),
            length,
        })
    }

    fn block(&self, index: u64) -> Result<Vec<u8>, String> {
        let path = self.folder.join(format!("{index}.block"));
        let start = index * BLOCK_BYTES;
        let wanted = BLOCK_BYTES.min(self.length.saturating_sub(start));
        if let Ok(bytes) = fs::read(&path)
            && bytes.len() as u64 == wanted
        {
            return Ok(bytes);
        }
        let range = format!("{start}-{}", start + wanted.saturating_sub(1));
        let bytes = curl(&["--range", &range, &self.url])?;
        if bytes.len() as u64 != wanted {
            return Err(format!(
                "{}: asked for bytes {range} and got {} bytes",
                self.url,
                bytes.len()
            ));
        }
        // Write under another name first, so an interrupted write is never
        // mistaken for a finished block.
        let partial = self.folder.join(format!("{index}.block.part"));
        fs::write(&partial, &bytes)
            .and_then(|()| fs::rename(&partial, &path))
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(bytes)
    }
}

/// The same read from place to place, as a file is.
#[derive(Debug)]
pub struct RangeReader {
    ranges: HttpRanges,
    at: u64,
    /// The block read last, by its number.
    held: Option<(u64, Vec<u8>)>,
}

impl RangeReader {
    /// Begins at the start of the file.
    pub fn new(ranges: HttpRanges) -> Self {
        Self {
            ranges,
            at: 0,
            held: None,
        }
    }
}

impl Read for RangeReader {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.ranges.length || into.is_empty() {
            return Ok(0);
        }
        let index = self.at / BLOCK_BYTES;
        if self.held.as_ref().is_none_or(|(held, _)| *held != index) {
            self.held = Some((index, self.ranges.block(index).map_err(io::Error::other)?));
        }
        let from = usize::try_from(self.at - index * BLOCK_BYTES).unwrap_or(usize::MAX);
        let rest = self.held.as_ref().and_then(|(_, block)| block.get(from..));
        let rest = rest.unwrap_or_default();
        let count = rest.len().min(into.len());
        into.iter_mut().zip(rest).for_each(|(to, from)| *to = *from);
        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for RangeReader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.ranges.length.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };
        self.at = at.ok_or_else(|| io::Error::other("before the start of the file"))?;
        Ok(self.at)
    }
}

impl ByteRanges for HttpRanges {
    fn len(&self) -> u64 {
        self.length
    }

    fn read(&self, start: u64, length: usize) -> Result<Vec<u8>, String> {
        let end = start.saturating_add(length as u64).min(self.length);
        let mut bytes = Vec::with_capacity(usize::try_from(end.saturating_sub(start)).unwrap_or(0));
        let mut position = start;
        while position < end {
            let index = position / BLOCK_BYTES;
            let block = self.block(index)?;
            let from = usize::try_from(position - index * BLOCK_BYTES).unwrap_or(usize::MAX);
            let to =
                usize::try_from((end - index * BLOCK_BYTES).min(BLOCK_BYTES)).unwrap_or(usize::MAX);
            let part = block
                .get(from..to)
                .ok_or_else(|| format!("{}: block {index} is too short", self.url))?;
            bytes.extend_from_slice(part);
            position += part.len() as u64;
            if part.is_empty() {
                break;
            }
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_far_away_is_read_from_place_to_place() {
        let folder = std::env::temp_dir().join(format!("ranges-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        // What is in the cache is not asked for.
        let length = BLOCK_BYTES + 10;
        fs::write(folder.join("length.txt"), length.to_string()).unwrap();
        fs::write(folder.join("0.block"), vec![1; BLOCK_BYTES as usize]).unwrap();
        fs::write(folder.join("1.block"), [2; 10]).unwrap();
        let ranges = HttpRanges::open("https://nowhere.invalid/", &folder).unwrap();
        let mut reader = RangeReader::new(ranges);
        let mut over_the_seam = [0; 8];
        reader.seek(SeekFrom::Start(BLOCK_BYTES - 4)).unwrap();
        reader.read_exact(&mut over_the_seam).unwrap();
        assert_eq!(over_the_seam, [1, 1, 1, 1, 2, 2, 2, 2]);
        assert_eq!(reader.seek(SeekFrom::End(-1)).unwrap(), length - 1);
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest).unwrap();
        assert_eq!(rest, [2]);
        assert!(
            reader
                .seek(SeekFrom::Current(-(length as i64) - 1))
                .is_err()
        );
        fs::remove_dir_all(&folder).unwrap();
    }
}
