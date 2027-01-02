//! Blobs as files under one folder, read and written off the frame thread.

use ow_port_storage::{
    StorageCapabilities, StorageError, StoragePort, StorageRequestId, StorageResponse,
    StorageSpace, is_safe_path,
};
use std::collections::HashSet;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

/// The number of threads reading and writing files when none is asked for.
const DEFAULT_WORKERS: usize = 4;

enum Work {
    Read,
    ReadRange { offset: u64, length: u64 },
    Write(Vec<u8>),
}

struct Job {
    id: StorageRequestId,
    path: String,
    work: Work,
}

/// A store whose blobs are the files under one folder.
///
/// Requests are carried out by a few worker threads, so a slow disk never
/// stalls a frame. The store never reaches outside its folder: paths are
/// checked with [`is_safe_path`] before any file is touched.
pub struct FileStorage {
    root: PathBuf,
    jobs: Option<Sender<Job>>,
    answers: Receiver<StorageResponse>,
    immediate: Vec<StorageResponse>,
    /// How many requests the worker threads hold that have not come back.
    outstanding: usize,
    cancelled: Arc<Mutex<HashSet<StorageRequestId>>>,
    next_id: u64,
    writable: bool,
    /// Whether a poll waits for every request made before it.
    in_step: bool,
}

impl FileStorage {
    /// A store over the folder `root` that can be read and written.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self::with_options(root, true, DEFAULT_WORKERS)
    }

    /// A store over the folder `root` that refuses writes.
    pub fn read_only(root: impl Into<PathBuf>) -> Self {
        Self::with_options(root, false, DEFAULT_WORKERS)
    }

    fn with_options(root: impl Into<PathBuf>, writable: bool, workers: usize) -> Self {
        let root: PathBuf = root.into();
        let (jobs, waiting) = channel::<Job>();
        let (finished, answers) = channel::<StorageResponse>();
        let waiting = Arc::new(Mutex::new(waiting));
        let cancelled = Arc::new(Mutex::new(HashSet::new()));
        for _ in 0..workers.max(1) {
            let (waiting, finished) = (Arc::clone(&waiting), finished.clone());
            let (cancelled, root) = (Arc::clone(&cancelled), root.clone());
            // If a thread cannot be started the others carry the load; with
            // none at all, requests stay unanswered, which callers already
            // handle as a slow store.
            let _ = thread::Builder::new()
                .name("file-storage".to_owned())
                .spawn(move || {
                    loop {
                        let job = {
                            let waiting = waiting.lock().unwrap_or_else(PoisonError::into_inner);
                            waiting.recv()
                        };
                        let Ok(job) = job else { break };
                        let was_cancelled = cancelled
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .remove(&job.id);
                        let result = if was_cancelled {
                            Err(StorageError::Cancelled)
                        } else {
                            carry_out(&root, &job.path, job.work)
                        };
                        let answer = StorageResponse {
                            id: job.id,
                            path: job.path,
                            result,
                        };
                        if finished.send(answer).is_err() {
                            break;
                        }
                    }
                });
        }
        Self {
            root,
            jobs: Some(jobs),
            answers,
            immediate: Vec::new(),
            outstanding: 0,
            cancelled,
            next_id: 0,
            writable,
            in_step: false,
        }
    }

    /// The same store, but every poll waits for all the requests made before
    /// it and answers them in the order they came, so that the same run reads
    /// the same files in the same frames however slow the disk is.
    #[must_use]
    pub fn in_step(mut self) -> Self {
        self.in_step = true;
        self
    }

    fn submit(&mut self, path: &str, work: Work) -> StorageRequestId {
        self.next_id += 1;
        let id = StorageRequestId(self.next_id);
        let refuse = |result| StorageResponse {
            id,
            path: path.to_owned(),
            result: Err(result),
        };
        if !is_safe_path(path) {
            self.immediate
                .push(refuse(StorageError::InvalidPath(path.to_owned())));
            return id;
        }
        if matches!(work, Work::Write(_)) && !self.writable {
            self.immediate.push(refuse(StorageError::ReadOnly));
            return id;
        }
        let job = Job {
            id,
            path: path.to_owned(),
            work,
        };
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok());
        if sent {
            self.outstanding += 1;
        } else {
            self.immediate.push(refuse(StorageError::Io(
                "the storage threads have stopped".to_owned(),
            )));
        }
        id
    }
}

impl Drop for FileStorage {
    fn drop(&mut self) {
        // Closing the channel lets every worker finish its job and stop.
        self.jobs = None;
    }
}

fn io_error(path: &str, error: &std::io::Error) -> StorageError {
    if error.kind() == ErrorKind::NotFound {
        StorageError::NotFound(path.to_owned())
    } else if matches!(
        error.kind(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded
    ) {
        StorageError::Full
    } else {
        StorageError::Io(format!("{path}: {error}"))
    }
}

fn carry_out(root: &Path, path: &str, work: Work) -> Result<Vec<u8>, StorageError> {
    let file = root.join(path);
    let failed = |error: std::io::Error| io_error(path, &error);
    match work {
        Work::Read => std::fs::read(&file).map_err(failed),
        Work::ReadRange { offset, length } => {
            let mut opened = std::fs::File::open(&file).map_err(failed)?;
            opened.seek(SeekFrom::Start(offset)).map_err(failed)?;
            let mut bytes = Vec::new();
            opened
                .take(length)
                .read_to_end(&mut bytes)
                .map_err(failed)?;
            Ok(bytes)
        }
        Work::Write(bytes) => {
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder).map_err(failed)?;
            }
            // Write beside the target and rename, so a reader never sees
            // half a file and a crash never leaves one.
            let mut partial = file.clone().into_os_string();
            partial.push(".part");
            let written = std::fs::File::create(&partial).and_then(|mut opened| {
                opened.write_all(&bytes)?;
                // On the disk before it takes the old file's name, or losing power
                // could leave neither.
                opened.sync_all()
            });
            if let Err(error) = written {
                // What of it was written is not left to take room on a disk that is full.
                let _ = std::fs::remove_file(&partial);
                return Err(failed(error));
            }
            std::fs::rename(&partial, &file).map_err(failed)?;
            Ok(Vec::new())
        }
    }
}

impl StoragePort for FileStorage {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            adapter_name: "local files".to_owned(),
            writable: self.writable,
            range_reads: true,
            remote: false,
        }
    }

    fn read(&mut self, path: &str) -> StorageRequestId {
        self.submit(path, Work::Read)
    }

    fn read_range(&mut self, path: &str, offset: u64, length: u64) -> StorageRequestId {
        self.submit(path, Work::ReadRange { offset, length })
    }

    fn write(&mut self, path: &str, bytes: Vec<u8>) -> StorageRequestId {
        self.submit(path, Work::Write(bytes))
    }

    fn cancel(&mut self, id: StorageRequestId) {
        self.cancelled
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id);
    }

    fn space(&mut self) -> Option<StorageSpace> {
        if !self.writable {
            return None;
        }
        // The folder is made with the first file in it.
        let there = self.root.ancestors().find(|folder| folder.is_dir());
        let there = there.unwrap_or(Path::new("."));
        let stats = fs4::statvfs(there).ok()?;
        Some(StorageSpace {
            left_bytes: stats.available_space().min(stats.total_space()),
            total_bytes: stats.total_space(),
        })
    }

    fn poll(&mut self) -> Vec<StorageResponse> {
        if self.in_step {
            self.settle();
        }
        let mut finished = std::mem::take(&mut self.immediate);
        for answer in self.answers.try_iter() {
            self.outstanding = self.outstanding.saturating_sub(1);
            finished.push(answer);
        }
        if !finished.is_empty() {
            // A request that finished before its cancellation was seen has
            // nothing left to cancel.
            let mut cancelled = self
                .cancelled
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            for answer in &finished {
                cancelled.remove(&answer.id);
            }
        }
        finished
    }

    fn settle(&mut self) {
        // Wait for the worker threads to hand back everything they hold.
        // If they have all stopped, nothing more will come.
        while self.outstanding > 0 {
            let Ok(answer) = self.answers.recv() else {
                self.outstanding = 0;
                break;
            };
            self.outstanding -= 1;
            self.immediate.push(answer);
        }
        // Answers come back in the order the threads finished; hand them
        // on in the order they were asked for, which is the same every run.
        self.immediate.sort_by_key(|answer| answer.id);
    }
}
