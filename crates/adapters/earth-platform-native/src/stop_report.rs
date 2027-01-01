//! Noticing that the game stopped by itself, and what is left of it for the next start.
//!
//! While the game runs, a file that the program holds locked says so, with what the game did
//! last. It is taken away when the game ends as it should. A file that nobody holds any more
//! was left by a game that did not: the next start makes the report of it. What a fault in
//! the program itself has to say is written beside it at once. Nothing leaves the computer.

use ow_port_platform::{FAULT_NAME, MAX_NOTE_BYTES};
use std::backtrace::Backtrace;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::SystemTime;

/// What the names of the two files begin with. The number of the process follows.
const RUNNING: &str = "running-";
const FAULT: &str = "fault-";
/// What they end with.
const ENDING: &str = ".txt";
/// The most of one fault that is kept, in bytes. The place where it happened comes first.
const MOST_OF_A_FAULT: usize = 24 * 1024;
/// What is said of a stop without a fault of the program's own.
const NO_WORD: &str = "The game left no word of why it stopped: it was ended from outside, the \
                       computer went off, or the driver of the graphics card failed.";

/// Takes what the game does last, and keeps it where it outlives the program.
#[derive(Clone)]
pub struct Notes(Sender<String>);

impl Notes {
    /// Takes a note in place of the one before. It is written beside the frames.
    pub fn leave(&self, doing: &str) {
        let end = doing.floor_char_boundary(MAX_NOTE_BYTES);
        let _ = self.0.send(doing.get(..end).unwrap_or_default().to_owned());
    }
}

/// The text with the player's own folder left out: its name is mostly theirs.
fn without_home(text: &str, home: Option<&Path>) -> String {
    let home = home.map(|home| home.to_string_lossy().into_owned());
    match home.filter(|home| home.len() > 1) {
        Some(home) => text.replace(&home, "~"),
        None => text.to_owned(),
    }
}

fn home() -> Option<PathBuf> {
    std::env::home_dir()
}

/// A text cut to so many bytes.
fn shortened(text: &str, most: usize) -> &str {
    text.get(..text.floor_char_boundary(most)).unwrap_or(text)
}

/// Watches over one run of the game.
pub struct StopWatch {
    running: PathBuf,
    fault: PathBuf,
    /// Held locked for as long as the game runs.
    held: Arc<Mutex<Option<File>>>,
    notes: Notes,
}

impl StopWatch {
    /// Makes the report of a game that stopped by itself, if one did, and watches over this
    /// one. `folder` is where the report goes, for the client to find under [`FAULT_NAME`].
    /// From now on, what a fault in the program has to say is kept there too.
    pub fn begin(folder: impl Into<PathBuf>, version: &str) -> io::Result<Self> {
        let watch = Self::begin_as(folder.into(), version, std::process::id())?;
        let (path, version) = (watch.fault.clone(), version.to_owned());
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            before(info);
            let thread = thread::current();
            let text = format!(
                "fault in {version}, in the thread {}: {info}\n{}",
                thread.name().unwrap_or("with no name"),
                Backtrace::force_capture()
            );
            write_fault(&path, &text);
        }));
        Ok(watch)
    }

    fn begin_as(folder: PathBuf, version: &str, process: u32) -> io::Result<Self> {
        std::fs::create_dir_all(&folder)?;
        make_report(&folder)?;
        let running = folder.join(format!("{RUNNING}{process}{ENDING}"));
        let fault = folder.join(format!("{FAULT}{process}{ENDING}"));
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&running)?;
        file.try_lock()?;
        let head = format!("version: {}\n", shortened(version, MAX_NOTE_BYTES));
        let held = Arc::new(Mutex::new(Some(file)));
        write_held(&held, &head);
        let (notes, taken) = channel::<String>();
        let writes = Arc::clone(&held);
        thread::Builder::new()
            .name("stop-notes".to_owned())
            .spawn(move || {
                while let Ok(note) = taken.recv() {
                    write_held(&writes, &format!("{head}{note}"));
                }
            })?;
        Ok(Self {
            running,
            fault,
            held,
            notes: Notes(notes),
        })
    }

    /// Where the game leaves what it does.
    pub fn notes(&self) -> Notes {
        self.notes.clone()
    }

    /// The game ended as it should, and leaves nothing.
    pub fn finish(&self) {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        // Let go first: some systems do not take away what is open.
        if held.take().is_some() {
            let _ = std::fs::remove_file(&self.running);
            let _ = std::fs::remove_file(&self.fault);
        }
    }

    /// The game could not go on, and says why itself.
    pub fn fail(&self, why: &str) {
        write_fault(&self.fault, why);
    }

    /// Has a program that is ended by the system, or by Control-C at a terminal, count as one
    /// that ended as it should. It ends at once, as it would without this.
    pub fn allow_being_ended(self: &Arc<Self>) -> Result<(), String> {
        let watch = Arc::clone(self);
        crate::stop::end_at_once_after(move || watch.finish())
    }
}

/// Adds what a fault has to say. The first says most, so it is kept.
fn write_fault(path: &Path, text: &str) {
    let text = without_home(text, home().as_deref());
    let length = std::fs::metadata(path).map_or(0, |about| about.len());
    if length > MOST_OF_A_FAULT as u64 {
        return;
    }
    let file = OpenOptions::new().create(true).append(true).open(path);
    // There is nobody left to tell if this does not work.
    let _ = file.and_then(|mut file| {
        file.write_all(shortened(&text, MOST_OF_A_FAULT).as_bytes())?;
        file.write_all(b"\n")
    });
}

fn write_held(held: &Mutex<Option<File>>, text: &str) {
    let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(file) = held.as_mut() {
        let _ = file
            .seek(SeekFrom::Start(0))
            .and_then(|_| file.write_all(text.as_bytes()))
            .and_then(|()| file.set_len(text.len() as u64));
    }
}

/// Reads a file of ours, which is short.
fn read_short(file: &mut File) -> String {
    let mut bytes = Vec::new();
    let most = (MOST_OF_A_FAULT * 2) as u64;
    let _ = file.take(most).read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Makes the report of the last game in the folder that stopped by itself, and takes away
/// what those left behind.
fn make_report(folder: &Path) -> io::Result<()> {
    let mut last: Option<(SystemTime, String)> = None;
    for entry in std::fs::read_dir(folder)?.flatten() {
        let name = entry.file_name();
        let Some(process) = name
            .to_str()
            .and_then(|name| name.strip_prefix(RUNNING)?.strip_suffix(ENDING))
        else {
            continue;
        };
        let opened = OpenOptions::new().read(true).write(true).open(entry.path());
        let Ok(mut file) = opened else {
            continue;
        };
        // Whoever holds it still runs.
        if file.try_lock().is_err() {
            continue;
        }
        let doing = read_short(&mut file);
        // One that has just begun has written nothing yet.
        if doing.is_empty() {
            continue;
        }
        let ended = file.metadata().and_then(|about| about.modified());
        let ended = ended.unwrap_or(SystemTime::UNIX_EPOCH);
        let fault = folder.join(format!("{FAULT}{process}{ENDING}"));
        let words = File::open(&fault).map(|mut file| read_short(&mut file));
        let words = words.ok().filter(|words| !words.trim().is_empty());
        let report = format!(
            "{}\n\nWhat the game did last:\n{doing}",
            words.as_deref().unwrap_or(NO_WORD).trim_end()
        );
        drop(file);
        let _ = std::fs::remove_file(entry.path());
        let _ = std::fs::remove_file(fault);
        if last.as_ref().is_none_or(|(newest, _)| *newest < ended) {
            last = Some((ended, report));
        }
    }
    match last {
        Some((_, report)) => std::fs::write(folder.join(FAULT_NAME), report),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("earth-stops-{name}-{}", std::process::id());
            Self(std::env::temp_dir().join(name))
        }

        fn report(&self) -> Option<String> {
            std::fs::read_to_string(self.0.join(FAULT_NAME)).ok()
        }

        fn begin(&self, process: u32) -> StopWatch {
            StopWatch::begin_as(self.0.clone(), "1 of a test", process).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Waits until the note is written.
    fn noted(folder: &Folder, process: u32, note: &str) {
        let path = folder.0.join(format!("{RUNNING}{process}{ENDING}"));
        for _ in 0..500 {
            if std::fs::read_to_string(&path).is_ok_and(|text| text.contains(note)) {
                return;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("{note} was not written");
    }

    /// Ends a game as a stop does: what it held is let go and stays where it is.
    fn dies(watch: StopWatch) {
        watch.held.lock().unwrap().take();
    }

    #[test]
    fn a_game_that_ends_as_it_should_leaves_nothing() {
        let folder = Folder::new("well");
        let watch = folder.begin(1);
        watch.fail("one of its jobs failed, and it went on");
        // Another one that is started meanwhile lets it be.
        folder.begin(2).finish();
        assert_eq!(folder.report(), None);
        watch.finish();
        folder.begin(3).finish();
        assert_eq!(folder.report(), None);
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 0);
    }

    #[test]
    fn a_game_that_was_killed_is_told_of_at_the_next_start() {
        let folder = Folder::new("killed");
        let watch = folder.begin(1);
        watch.notes().leave(&"long ".repeat(1_000));
        watch.notes().leave("doing: Driving\n");
        noted(&folder, 1, "Driving");
        dies(watch);
        let next = folder.begin(1);
        let report = folder.report().unwrap();
        for part in [NO_WORD, "version: 1 of a test", "doing: Driving"] {
            assert!(report.contains(part), "{part} in {report}");
        }
        assert!(!report.contains("long"));
        next.finish();
        // It stays until the player has said what is to become of it.
        folder.begin(1).finish();
        assert!(folder.report().is_some());
    }

    #[test]
    fn a_fault_says_where_it_was_and_nothing_of_who_plays() {
        let folder = Folder::new("fault");
        let watch = folder.begin(1);
        let home = home().unwrap();
        watch.fail(&format!("fault at {}/code/a.rs:3", home.display()));
        watch.fail(&"x".repeat(MOST_OF_A_FAULT * 2));
        watch.fail("the last of many");
        dies(watch);
        folder.begin(2).finish();
        let report = folder.report().unwrap();
        assert!(report.contains("fault at ~/code/a.rs:3"), "{report:.200}");
        assert!(!report.contains(NO_WORD) && !report.contains("the last of many"));
        assert!(report.len() < 64 * 1024);
    }
}
