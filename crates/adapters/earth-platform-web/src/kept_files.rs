//! Files kept by the browser itself, for what is too large for its local storage: pictures
//! and moments of play.

use crate::fetch_storage::Shared;
use ow_port_storage::{
    StorageCapabilities, StorageError, StoragePort, StorageRequestId, StorageResponse, is_safe_path,
};
use std::sync::{Arc, Mutex, PoisonError};

/// A store in a database the browser keeps for this site, which outlives the page. How much
/// it takes is up to the browser, and usually far more than a player fills. Every request is
/// answered at a later poll. Outside a browser every request reports a failure, so the
/// workspace builds and tests everywhere.
pub struct KeptFiles {
    shared: Arc<Mutex<Shared>>,
    next_id: u64,
}

/// What of a file is asked for.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Part {
    /// All of it.
    Whole,
    /// So many bytes from an offset on.
    Range(u64, u64),
}

impl Part {
    /// The part of these bytes.
    #[cfg_attr(not(target_arch = "wasm32"), expect(dead_code, reason = "a browser's"))]
    pub(crate) fn of(self, bytes: Vec<u8>) -> Vec<u8> {
        let Self::Range(offset, length) = self else {
            return bytes;
        };
        let place = |at: u64| usize::try_from(at).unwrap_or(usize::MAX).min(bytes.len());
        let (from, to) = (place(offset), place(offset.saturating_add(length)));
        bytes.get(from..to).unwrap_or_default().to_vec()
    }
}

impl KeptFiles {
    /// The files of the site the page belongs to.
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Mutex::new(Shared::default())),
            next_id: 0,
        }
    }

    fn ask(
        &mut self,
        path: &str,
        act: impl FnOnce(&Arc<Mutex<Shared>>, StorageRequestId) -> Result<(), StorageError>,
    ) -> StorageRequestId {
        self.next_id += 1;
        let id = StorageRequestId(self.next_id);
        let begun = if is_safe_path(path) {
            act(&self.shared, id)
        } else {
            Err(StorageError::InvalidPath(path.to_owned()))
        };
        if let Err(error) = begun {
            let mut shared = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
            shared.finished.push(StorageResponse {
                id,
                path: path.to_owned(),
                result: Err(error),
            });
        }
        id
    }
}

impl Default for KeptFiles {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_arch = "wasm32")]
use crate::browser::{keep_file, read_kept_file};

#[cfg(not(target_arch = "wasm32"))]
fn read_kept_file(
    _shared: &Arc<Mutex<Shared>>,
    _id: StorageRequestId,
    path: &str,
    _part: Part,
) -> Result<(), StorageError> {
    Err(StorageError::Io(format!("{path}: there is no browser")))
}

#[cfg(not(target_arch = "wasm32"))]
fn keep_file(
    _shared: &Arc<Mutex<Shared>>,
    _id: StorageRequestId,
    path: &str,
    _bytes: &[u8],
) -> Result<(), StorageError> {
    Err(StorageError::Io(format!("{path}: there is no browser")))
}

impl StoragePort for KeptFiles {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            adapter_name: "browser database".to_owned(),
            writable: true,
            range_reads: true,
            remote: false,
        }
    }

    fn read(&mut self, path: &str) -> StorageRequestId {
        self.ask(path, |shared, id| {
            read_kept_file(shared, id, path, Part::Whole)
        })
    }

    fn read_range(&mut self, path: &str, offset: u64, length: u64) -> StorageRequestId {
        self.ask(path, |shared, id| {
            read_kept_file(shared, id, path, Part::Range(offset, length))
        })
    }

    fn write(&mut self, path: &str, bytes: Vec<u8>) -> StorageRequestId {
        self.ask(path, |shared, id| keep_file(shared, id, path, &bytes))
    }

    fn cancel(&mut self, id: StorageRequestId) {
        let mut shared = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(answer) = shared.finished.iter_mut().find(|answer| answer.id == id) {
            answer.result = Err(StorageError::Cancelled);
        } else if id.0 <= self.next_id {
            shared.cancelled.insert(id);
        }
    }

    fn poll(&mut self) -> Vec<StorageResponse> {
        let mut shared = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut shared.finished)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_a_browser_every_request_is_answered_with_what_is_wrong() {
        let mut files = KeptFiles::new();
        let (bad, read, write) = (
            files.read("../secret"),
            files.read("studio/index"),
            files.write("studio/index", vec![1]),
        );
        let answers = files.poll();
        let of = |id| {
            let answer = answers.iter().find(|answer| answer.id == id).unwrap();
            answer.result.clone().unwrap_err()
        };
        assert!(matches!(of(bad), StorageError::InvalidPath(_)));
        assert!(matches!(of(read), StorageError::Io(_)));
        assert!(matches!(of(write), StorageError::Io(_)));
        assert!(files.poll().is_empty());
    }
}
