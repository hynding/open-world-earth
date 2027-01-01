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
use std::time::Duration;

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

/// How many times something is asked for before it is given up, and how long after the first
/// time it is asked for again. Each wait after that is twice as long.
const ATTEMPTS: u32 = 5;
const FIRST_WAIT: Duration = Duration::from_secs(1);
/// How `curl` ends its words on a file that is not there.
const MISSING: [&str; 3] = ["error: 403", "error: 404", "error: 410"];
/// How many small answers are asked for at once.
const PARALLEL_ASKS: usize = 8;

/// What `curl` gives for these words, such as an address, or `None` if nothing is there.
///
/// It is begun anew after a failure. `curl` would do that by itself, but what had come before the
/// line broke would then stand before what comes after it.
pub(crate) fn answer(words: &[&str]) -> Result<Option<Vec<u8>>, FetchError> {
    let mut why = String::new();
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            std::thread::sleep(FIRST_WAIT * 2u32.pow(attempt - 1));
        }
        let output = Command::new("curl")
            .args(["--silent", "--show-error", "--location", "--fail"])
            .args(words)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| FetchError(format!("could not run curl: {error}")))?;
        if output.status.success() {
            return Ok(Some(output.stdout));
        }
        why = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        if MISSING.iter().any(|status| why.ends_with(status)) {
            return Ok(None);
        }
    }
    Err(FetchError(why))
}

/// Asks `curl` with these words for each address, several at once. What does not come is
/// `None`, in the order of the addresses.
fn ask_each(words: &[&str], urls: &[String]) -> Result<Vec<Option<String>>, FetchError> {
    let ask = |url: &String| {
        let words: Vec<&str> = words.iter().copied().chain([url.as_str()]).collect();
        let bytes =
            answer(&words).map_err(|FetchError(why)| FetchError(format!("{url}: {why}")))?;
        Ok(bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
    };
    let mut answers = Vec::with_capacity(urls.len());
    for some in urls.chunks(PARALLEL_ASKS) {
        let these: Vec<Result<Option<String>, FetchError>> = std::thread::scope(|scope| {
            let asks: Vec<_> = some
                .iter()
                .map(|url| scope.spawn(move || ask(url)))
                .collect();
            let gone = || Err(FetchError("a download was broken off".to_owned()));
            asks.into_iter()
                .map(|ask| ask.join().unwrap_or_else(|_| gone()))
                .collect()
        });
        for answer in these {
            answers.push(answer?);
        }
    }
    Ok(answers)
}

/// The text at each address, or `None` where there is nothing.
pub fn texts(urls: &[String]) -> Result<Vec<Option<String>>, FetchError> {
    ask_each(&[], urls)
}

/// How many bytes the file at each address has, or `None` where there is none.
pub fn sizes(urls: &[String]) -> Result<Vec<Option<u64>>, FetchError> {
    let heads = ask_each(&["--head"], urls)?;
    Ok(heads
        .into_iter()
        .map(|head| Some(size_in(&head?)))
        .collect())
}

/// The length that the last of several answers tells, 0 if it tells none.
fn size_in(head: &str) -> u64 {
    let mut lengths = head.lines().filter_map(|line| {
        let (name, value) = line.split_once(':')?;
        let is_it = name.eq_ignore_ascii_case("content-length");
        is_it.then(|| value.trim().parse().ok())?
    });
    lengths.next_back().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_of_a_file_is_read_from_the_last_answer() {
        let head = "HTTP/1.1 200 Connection Established\r\ncontent-length: 3\r\n\r\n\
                    HTTP/1.1 200 OK\r\nContent-Length: 1234\r\nETag: \"a:b\"\r\n";
        assert_eq!(size_in(head), 1234);
        assert_eq!(size_in("HTTP/1.1 200 OK\r\n"), 0);
    }
}
