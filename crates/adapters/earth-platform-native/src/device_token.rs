//! The private number that lets a server know this device again.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::PathBuf;

/// The file the number is kept in, under the user's configuration folder.
const TOKEN_FILE: &str = "open-world-earth/device-token";

fn token_path() -> Option<PathBuf> {
    let folder = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(folder.join(TOKEN_FILE))
}

fn fresh() -> u64 {
    // The standard library seeds each hasher from the system's random
    // source, which is all the randomness this needs.
    let mut number = 0;
    while number == 0 {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(u64::from(std::process::id()));
        number = hasher.finish();
    }
    number
}

/// This device's private number: read from the user's configuration
/// folder, or made and kept there the first time. A server puts a
/// player who comes back with the same number where they were. When the
/// folder cannot be written the number lasts only for this run. Never 0.
pub fn device_token() -> u64 {
    let Some(path) = token_path() else {
        return fresh();
    };
    if let Some(kept) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok())
        .filter(|number| *number != 0)
    {
        return kept;
    }
    let number = fresh();
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let _ = std::fs::write(&path, number.to_string());
    number
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_numbers_are_never_nothing_and_differ() {
        let (a, b) = (fresh(), fresh());
        assert!(a != 0 && b != 0 && a != b);
    }
}
