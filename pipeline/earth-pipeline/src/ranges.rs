//! Reading parts of a large file on a web server.
//!
//! Open map tables are a gigabyte or more each, and a region needs a few
//! megabytes of one. The file is treated as fixed-size blocks; a block is
//! fetched with a range request the first time any byte of it is wanted and
//! kept in the cache folder, so a build can be repeated without the network.

use earth_table_parquet::ByteRanges;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The size of one cached block, in bytes.
const BLOCK_BYTES: u64 = 4 << 20;
/// How many times a failed request is tried again.
const RETRIES: &str = "4";

/// A file on a web server that answers range requests, read block by block
/// through a cache folder.
#[derive(Debug)]
pub struct HttpRanges {
    url: String,
    folder: PathBuf,
    length: u64,
}

fn curl(arguments: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--retry",
            RETRIES,
            "--retry-all-errors",
        ])
        .args(arguments)
        .output()
        .map_err(|error| format!("could not run curl: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "curl {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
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
