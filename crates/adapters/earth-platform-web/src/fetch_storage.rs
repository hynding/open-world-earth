//! Blobs fetched from a web server.

use ow_port_storage::{
    StorageCapabilities, StorageError, StoragePort, StorageRequestId, StorageResponse, is_safe_path,
};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

/// What the store and the browser's callbacks share.
#[derive(Default)]
pub(crate) struct Shared {
    pub(crate) finished: Vec<StorageResponse>,
    pub(crate) cancelled: HashSet<StorageRequestId>,
}

/// A read-only store whose blobs are fetched from under one web address.
///
/// The browser does the fetching in the background and the answers are
/// collected at the next poll. Outside a browser every read reports a
/// failure, so the workspace builds and tests everywhere.
pub struct FetchStorage {
    base_url: String,
    shared: Arc<Mutex<Shared>>,
    next_id: u64,
}

impl FetchStorage {
    /// A store that fetches `path` from `base_url/path`. The address may be
    /// relative to the page, such as `tiles`.
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_owned(),
            shared: Arc::new(Mutex::new(Shared::default())),
            next_id: 0,
        }
    }

    /// The address a path is fetched from.
    pub fn url_of(&self, path: &str) -> String {
        format!("{}/{path}", self.base_url)
    }

    fn answer(&mut self, id: StorageRequestId, path: &str, error: StorageError) {
        self.shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .finished
            .push(StorageResponse {
                id,
                path: path.to_owned(),
                result: Err(error),
            });
    }

    fn start(&mut self, path: &str, range: Option<(u64, u64)>) -> StorageRequestId {
        self.next_id += 1;
        let id = StorageRequestId(self.next_id);
        if !is_safe_path(path) {
            self.answer(id, path, StorageError::InvalidPath(path.to_owned()));
            return id;
        }
        #[cfg(target_arch = "wasm32")]
        crate::browser::fetch(&self.shared, id, path, &self.url_of(path), range);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = range;
            let why = format!("{}: fetching needs a browser", self.url_of(path));
            self.answer(id, path, StorageError::Io(why));
        }
        id
    }
}

impl StoragePort for FetchStorage {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            adapter_name: format!("fetch from {}", self.base_url),
            writable: false,
            range_reads: true,
            remote: true,
        }
    }

    fn read(&mut self, path: &str) -> StorageRequestId {
        self.start(path, None)
    }

    fn read_range(&mut self, path: &str, offset: u64, length: u64) -> StorageRequestId {
        self.start(path, Some((offset, length)))
    }

    fn write(&mut self, path: &str, _bytes: Vec<u8>) -> StorageRequestId {
        self.next_id += 1;
        let id = StorageRequestId(self.next_id);
        let error = if is_safe_path(path) {
            StorageError::ReadOnly
        } else {
            StorageError::InvalidPath(path.to_owned())
        };
        self.answer(id, path, error);
        id
    }

    fn cancel(&mut self, id: StorageRequestId) {
        // The fetch is left to finish (the browser keeps the bytes in its
        // cache for next time); only its answer changes.
        if id.0 <= self.next_id {
            let mut shared = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
            if !shared.finished.iter().any(|answer| answer.id == id) {
                shared.cancelled.insert(id);
            }
        }
    }

    fn poll(&mut self) -> Vec<StorageResponse> {
        std::mem::take(
            &mut self
                .shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .finished,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_join_the_base_and_the_path() {
        let storage = FetchStorage::new("https://example.org/tiles/");
        assert_eq!(
            storage.url_of("terrain/base/index.txt"),
            "https://example.org/tiles/terrain/base/index.txt"
        );
    }

    #[test]
    fn unsafe_paths_and_writes_are_refused_everywhere() {
        let mut storage = FetchStorage::new("tiles");
        let bad = storage.read("../secret");
        let write = storage.write("a.bin", vec![1]);
        let answers = storage.poll();
        assert!(
            answers.iter().any(|answer| answer.id == bad
                && matches!(answer.result, Err(StorageError::InvalidPath(_))))
        );
        assert!(
            answers
                .iter()
                .any(|answer| answer.id == write && answer.result == Err(StorageError::ReadOnly))
        );
        assert!(storage.poll().is_empty());
    }
}
