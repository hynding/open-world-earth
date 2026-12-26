//! Blobs kept by the browser itself, for saved games.

use ow_port_storage::{
    StorageCapabilities, StorageError, StoragePort, StorageRequestId, StorageResponse, is_safe_path,
};

/// What goes in front of every name, so that nothing else the site keeps
/// is touched.
const NAME_PREFIX: &str = "open-world-earth.kept/";

/// Where the browser keeps text under names.
trait TextStore: Send {
    /// The text under `name`, if there is any.
    fn get(&self, name: &str) -> Option<String>;
    /// Keeps `text` under `name`, or says why it was not kept.
    fn set(&mut self, name: &str, text: &str) -> Result<(), String>;
}

/// The site's local storage.
#[cfg(target_arch = "wasm32")]
struct SiteStore;

#[cfg(target_arch = "wasm32")]
impl TextStore for SiteStore {
    fn get(&self, name: &str) -> Option<String> {
        crate::browser::kept_text(name)
    }

    fn set(&mut self, name: &str, text: &str) -> Result<(), String> {
        crate::browser::keep_text(name, text)
    }
}

/// What stands in for it outside a browser: nothing outlives the program.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct SiteStore(std::collections::BTreeMap<String, String>);

#[cfg(not(target_arch = "wasm32"))]
impl TextStore for SiteStore {
    fn get(&self, name: &str) -> Option<String> {
        self.0.get(name).cloned()
    }

    fn set(&mut self, name: &str, text: &str) -> Result<(), String> {
        self.0.insert(name.to_owned(), text.to_owned());
        Ok(())
    }
}

/// A store in the browser's local storage for this site, which outlives
/// the page. A site may keep about five million characters there, and a
/// byte takes two, so it is for small things such as saved games. Every
/// request is answered at once.
pub struct KeptStorage {
    texts: Box<dyn TextStore>,
    finished: Vec<StorageResponse>,
    next_id: u64,
}

impl KeptStorage {
    /// The store of the site the page belongs to.
    pub fn new() -> Self {
        #[cfg(target_arch = "wasm32")]
        let texts = SiteStore;
        #[cfg(not(target_arch = "wasm32"))]
        let texts = SiteStore::default();
        Self {
            texts: Box::new(texts),
            finished: Vec::new(),
            next_id: 0,
        }
    }

    fn answer(
        &mut self,
        path: &str,
        act: impl FnOnce(&mut dyn TextStore, &str) -> Result<Vec<u8>, StorageError>,
    ) -> StorageRequestId {
        self.next_id += 1;
        let id = StorageRequestId(self.next_id);
        let result = if is_safe_path(path) {
            act(self.texts.as_mut(), &format!("{NAME_PREFIX}{path}"))
        } else {
            Err(StorageError::InvalidPath(path.to_owned()))
        };
        self.finished.push(StorageResponse {
            id,
            path: path.to_owned(),
            result,
        });
        id
    }
}

impl Default for KeptStorage {
    fn default() -> Self {
        Self::new()
    }
}

fn load(texts: &dyn TextStore, name: &str, path: &str) -> Result<Vec<u8>, StorageError> {
    let text = texts
        .get(name)
        .ok_or_else(|| StorageError::NotFound(path.to_owned()))?;
    from_hex(&text).ok_or_else(|| StorageError::Io(format!("{path} is not what was kept")))
}

/// Two characters from 0 to 9 and a to f for every byte.
fn to_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 15])
        .filter_map(|half| char::from_digit(u32::from(half), 16))
        .collect()
}

/// The bytes [`to_hex`] wrote, or nothing when `text` is not its work.
fn from_hex(text: &str) -> Option<Vec<u8>> {
    let halves = text
        .chars()
        .map(|letter| letter.to_digit(16).and_then(|half| u8::try_from(half).ok()))
        .collect::<Option<Vec<u8>>>()?;
    halves
        .chunks(2)
        .map(|pair| match pair {
            [high, low] => Some(high << 4 | low),
            _ => None,
        })
        .collect()
}

impl StoragePort for KeptStorage {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            adapter_name: "browser local storage".to_owned(),
            writable: true,
            range_reads: true,
            remote: false,
        }
    }

    fn read(&mut self, path: &str) -> StorageRequestId {
        self.answer(path, |texts, name| load(texts, name, path))
    }

    fn read_range(&mut self, path: &str, offset: u64, length: u64) -> StorageRequestId {
        self.answer(path, |texts, name| {
            let bytes = load(texts, name, path)?;
            let place = |at: u64| usize::try_from(at).unwrap_or(usize::MAX).min(bytes.len());
            let (from, to) = (place(offset), place(offset.saturating_add(length)));
            Ok(bytes.get(from..to).unwrap_or_default().to_vec())
        })
    }

    fn write(&mut self, path: &str, bytes: Vec<u8>) -> StorageRequestId {
        self.answer(path, |texts, name| {
            texts
                .set(name, &to_hex(&bytes))
                .map(|()| Vec::new())
                .map_err(StorageError::Io)
        })
    }

    fn cancel(&mut self, id: StorageRequestId) {
        if let Some(answer) = self.finished.iter_mut().find(|answer| answer.id == id) {
            answer.result = Err(StorageError::Cancelled);
        }
    }

    fn poll(&mut self) -> Vec<StorageResponse> {
        std::mem::take(&mut self.finished)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_browser_keeps_passes_the_storage_checks() {
        ow_conformance::check_storage(&mut KeptStorage::new())
            .into_result()
            .unwrap();
    }

    #[test]
    fn every_byte_survives_as_text_and_nonsense_does_not_read() {
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(from_hex(&to_hex(&bytes)), Some(bytes));
        assert_eq!(from_hex("abc"), None);
        assert_eq!(from_hex("zz"), None);
        assert_eq!(from_hex(""), Some(Vec::new()));
    }
}
