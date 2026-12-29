//! Files passed between a player and the game through their browser: given as
//! downloads, and taken with the browser's own list of files.

use ow_port_platform::{FileError, FilePort, TakenFile, is_plain_file_name};
use std::sync::{Arc, Mutex, PoisonError};

/// The files of whoever plays in this browser. Outside one there are none.
#[derive(Debug, Default)]
pub struct WebFiles {
    /// What the player chose, as it is read.
    taken: Arc<Mutex<Vec<TakenFile>>>,
}

impl WebFiles {
    /// The files this browser has.
    pub fn new() -> Self {
        Self::default()
    }
}

impl FilePort for WebFiles {
    fn give(&mut self, name: &str, bytes: &[u8]) -> Result<String, FileError> {
        if !is_plain_file_name(name) {
            return Err(FileError::BadName(name.to_owned()));
        }
        give_file(name, bytes).map_err(FileError::Refused)?;
        Ok("your downloads".to_owned())
    }

    fn ask(&mut self, ending: &str) -> Result<String, FileError> {
        ask_for_files(ending, &self.taken).map_err(FileError::Refused)?;
        Ok(String::new())
    }

    fn poll(&mut self) -> Vec<TakenFile> {
        std::mem::take(&mut *self.taken.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(target_arch = "wasm32")]
fn give_file(name: &str, bytes: &[u8]) -> Result<(), String> {
    crate::browser::give_file(name, bytes)
}

#[cfg(target_arch = "wasm32")]
fn ask_for_files(ending: &str, taken: &Arc<Mutex<Vec<TakenFile>>>) -> Result<(), String> {
    crate::browser::ask_for_files(ending, taken);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn give_file(_name: &str, _bytes: &[u8]) -> Result<(), String> {
    Err("there is no browser".to_owned())
}

#[cfg(not(target_arch = "wasm32"))]
fn ask_for_files(_ending: &str, _taken: &Arc<Mutex<Vec<TakenFile>>>) -> Result<(), String> {
    Err("there is no browser".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_a_browser_nothing_is_passed_on() {
        let mut files = WebFiles::new();
        let bad = files.give("../a", b"");
        assert_eq!(bad, Err(FileError::BadName("../a".to_owned())));
        assert!(matches!(files.give("a", b""), Err(FileError::Refused(_))));
        assert!(files.ask(".scenario").is_err() && files.poll().is_empty());
    }
}
