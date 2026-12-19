//! Downloading sources into a cache folder.
//!
//! Downloads are done by the `curl` command, which already knows about the
//! machine's proxy and certificates. A file that is already in the cache is
//! not fetched again, so a build can be repeated without the network.

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Why a download failed.
#[derive(Debug)]
pub struct FetchError(pub String);

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "download failed: {}", self.0)
    }
}

impl std::error::Error for FetchError {}

/// How many downloads run at once when fetching many small files.
const PARALLEL_DOWNLOADS: &str = "12";
/// How many times a failed download is tried again.
const RETRIES: &str = "4";

/// One file to fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    /// Where the file is on the network.
    pub url: String,
    /// Where it goes in the cache.
    pub path: PathBuf,
}

/// Fetches every file that is not already in the cache. Returns how many
/// were downloaded.
pub fn fetch_all(downloads: &[Download]) -> Result<usize, FetchError> {
    let missing: Vec<&Download> = downloads
        .iter()
        .filter(|download| !is_present(&download.path))
        .collect();
    if missing.is_empty() {
        return Ok(0);
    }
    let mut config = String::new();
    for download in &missing {
        if let Some(folder) = download.path.parent() {
            fs::create_dir_all(folder)
                .map_err(|error| FetchError(format!("{}: {error}", folder.display())))?;
        }
        // Download to a temporary name, so that an interrupted download is
        // never mistaken for a finished file.
        config.push_str(&format!(
            "url = \"{}\"\noutput = \"{}\"\n",
            download.url,
            partial(&download.path).display()
        ));
    }
    let mut child = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--retry",
            RETRIES,
            "--retry-all-errors",
        ])
        .args([
            "--parallel",
            "--parallel-max",
            PARALLEL_DOWNLOADS,
            "--config",
            "-",
        ])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|error| FetchError(format!("could not run curl: {error}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(config.as_bytes())
            .map_err(|error| FetchError(error.to_string()))?;
    }
    let status = child
        .wait()
        .map_err(|error| FetchError(error.to_string()))?;
    if !status.success() {
        return Err(FetchError(format!(
            "curl exited with {status} while fetching {} files",
            missing.len()
        )));
    }
    for download in &missing {
        fs::rename(partial(&download.path), &download.path)
            .map_err(|error| FetchError(format!("{} did not arrive: {error}", download.url)))?;
    }
    Ok(missing.len())
}

fn partial(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

fn is_present(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
}
