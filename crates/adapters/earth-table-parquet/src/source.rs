//! Where a table's bytes come from.

use bytes::Bytes;
use parquet::errors::{ParquetError, Result as ParquetResult};
use parquet::file::reader::{ChunkReader, Length};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

/// How many bytes a sequential read asks its source for at a time.
const READ_AHEAD_BYTES: usize = 1 << 20;

/// A source of byte ranges: a file, or an object on a server that answers
/// range requests. Implementations are expected to cache, since a table
/// reader asks for many small neighbouring ranges.
pub trait ByteRanges: Send + Sync {
    /// The total length in bytes.
    fn len(&self) -> u64;
    /// True when the source holds no bytes.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// The `length` bytes starting at `start`, or fewer at the end of the
    /// source. The error text says what went wrong.
    fn read(&self, start: u64, length: usize) -> Result<Vec<u8>, String>;
}

/// A file on disk as a source of byte ranges.
pub struct FileRanges {
    file: Mutex<File>,
    length: u64,
}

impl FileRanges {
    /// Opens a file. The error text says what went wrong.
    pub fn open(path: &Path) -> Result<Self, String> {
        let describe = |error: std::io::Error| format!("{}: {error}", path.display());
        let file = File::open(path).map_err(describe)?;
        let length = file.metadata().map_err(describe)?.len();
        Ok(Self {
            file: Mutex::new(file),
            length,
        })
    }
}

impl ByteRanges for FileRanges {
    fn len(&self) -> u64 {
        self.length
    }

    fn read(&self, start: u64, length: usize) -> Result<Vec<u8>, String> {
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        file.seek(SeekFrom::Start(start))
            .map_err(|error| error.to_string())?;
        let mut bytes = Vec::new();
        file.by_ref()
            .take(length as u64)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        Ok(bytes)
    }
}

/// Adapts [`ByteRanges`] to what the Parquet reader wants.
pub(crate) struct Chunks {
    source: Arc<dyn ByteRanges>,
}

impl Chunks {
    pub(crate) fn new(source: Arc<dyn ByteRanges>) -> Self {
        Self { source }
    }
}

impl Length for Chunks {
    fn len(&self) -> u64 {
        self.source.len()
    }
}

impl ChunkReader for Chunks {
    type T = Sequential;

    fn get_read(&self, start: u64) -> ParquetResult<Self::T> {
        Ok(Sequential {
            source: Arc::clone(&self.source),
            position: start,
            buffer: Vec::new(),
            consumed: 0,
        })
    }

    fn get_bytes(&self, start: u64, length: usize) -> ParquetResult<Bytes> {
        let bytes = self
            .source
            .read(start, length)
            .map_err(ParquetError::General)?;
        if bytes.len() < length {
            return Err(ParquetError::EOF(format!(
                "wanted {length} bytes at {start} but the source ended after {}",
                bytes.len()
            )));
        }
        Ok(Bytes::from(bytes))
    }
}

/// Reads forward from a position, fetching a block at a time.
pub(crate) struct Sequential {
    source: Arc<dyn ByteRanges>,
    position: u64,
    buffer: Vec<u8>,
    consumed: usize,
}

impl Read for Sequential {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.consumed >= self.buffer.len() {
            let remaining = self.source.len().saturating_sub(self.position);
            if remaining == 0 {
                return Ok(0);
            }
            let wanted = READ_AHEAD_BYTES
                .max(out.len())
                .min(usize::try_from(remaining).unwrap_or(usize::MAX));
            self.buffer = self
                .source
                .read(self.position, wanted)
                .map_err(std::io::Error::other)?;
            self.consumed = 0;
            self.position += self.buffer.len() as u64;
            if self.buffer.is_empty() {
                return Ok(0);
            }
        }
        let available = self.buffer.get(self.consumed..).unwrap_or(&[]);
        let count = available.len().min(out.len());
        if let (Some(target), Some(from)) = (out.get_mut(..count), available.get(..count)) {
            target.copy_from_slice(from);
        }
        self.consumed += count;
        Ok(count)
    }
}
