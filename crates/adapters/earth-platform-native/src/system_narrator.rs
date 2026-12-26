//! A narrator that speaks with the computer's own voices.

use ow_port_voice::{NARRATION_PERCENT, NarratorPort, NarratorState};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// How many words a minute the programs that count them say at the usual
/// speed.
const USUAL_WORDS_A_MINUTE: u32 = 175;
/// The most of a text that is read, in bytes. It fits in what the system
/// holds between two programs, so that handing it over never waits.
const READ_MOST: usize = 4_000;
/// What has Windows read what it is given. The speed goes from -10, a third
/// of the usual, to 10, three times it.
const WINDOWS_SCRIPT: &str = "Add-Type -AssemblyName System.Speech; \
     $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
     $s.Rate = [int]$env:OW_NARRATOR_RATE; \
     $r = New-Object System.IO.StreamReader([Console]::OpenStandardInput(), [Text.Encoding]::UTF8); \
     $s.Speak($r.ReadToEnd())";

/// A program that reads aloud what it is given on its standard input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Voice {
    /// `say` on a Mac.
    Say,
    /// Windows' voices, through `PowerShell`.
    Windows,
    /// Speech Dispatcher, which speaks as a Linux user has set up.
    Dispatcher,
    /// `espeak-ng`, for a Linux with no Speech Dispatcher.
    Espeak,
}

impl Voice {
    /// Those this system may have, the best first.
    fn all() -> &'static [Self] {
        if cfg!(target_os = "macos") {
            &[Self::Say]
        } else if cfg!(windows) {
            &[Self::Windows]
        } else {
            &[Self::Dispatcher, Self::Espeak]
        }
    }

    fn program(self) -> &'static str {
        match self {
            Self::Say => "say",
            Self::Windows => "powershell.exe",
            Self::Dispatcher => "spd-say",
            Self::Espeak => "espeak-ng",
        }
    }

    /// The program told to read its input at `percent` of the usual speed.
    /// The text itself is never part of the command.
    fn command(self, program: &Path, percent: u32) -> Command {
        let mut command = Command::new(program);
        let words = (USUAL_WORDS_A_MINUTE * percent / 100).to_string();
        match self {
            Self::Say => command.args(["-f", "-", "-r", &words]),
            Self::Windows => command
                .args(["-NoProfile", "-NonInteractive", "-Command", WINDOWS_SCRIPT])
                .env("OW_NARRATOR_RATE", steps(percent, 10).to_string()),
            Self::Dispatcher => {
                let rate = steps(percent, 100).to_string();
                command.args(["--wait", "--pipe-mode", "--rate", &rate])
            }
            Self::Espeak => command.args(["--stdin", "-s", &words]),
        };
        command
    }
}

/// A speed on a scale from `-most`, a third of the usual, to `most`, three times it.
fn steps(percent: u32, most: i32) -> i32 {
    let times = f64::from(percent.max(1)) / 100.0;
    (times.log(3.0) * f64::from(most)).round() as i32
}

/// Where a program is among the folders programs are looked for in.
fn find(program: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|folder| folder.join(program))
        .find(|path| path.is_file())
}

/// Text with nothing in it but words, and no longer than is read. Control
/// characters go, and so does what the programs would take for orders: a line that
/// starts with "!-!" for Speech Dispatcher, and "[[" for a Mac and espeak-ng.
fn plain(text: &str) -> String {
    let mut words = String::new();
    for c in text.trim_start_matches([' ', '!']).chars() {
        let twice = c == '[' && words.ends_with('[');
        let c = if c.is_control() || twice { ' ' } else { c };
        if words.len() + c.len_utf8() > READ_MOST {
            break;
        }
        words.push(c);
    }
    words
}

/// Reads text aloud with the voices the system has, each text by a program
/// of its own that is stopped when it is no longer wanted.
#[derive(Debug, Default)]
pub struct SystemNarrator {
    /// What reads, once it was looked for; `None` in it where there is nothing.
    voice: Option<Option<(Voice, PathBuf)>>,
    reading: Option<Child>,
    /// Why the last text was not read.
    problem: Option<String>,
}

impl SystemNarrator {
    /// The narrator. Nothing is looked for until it is asked for.
    pub fn new() -> Self {
        Self::default()
    }

    fn voice(&mut self) -> Option<(Voice, PathBuf)> {
        self.voice
            .get_or_insert_with(|| {
                Voice::all()
                    .iter()
                    .find_map(|voice| Some((*voice, find(voice.program())?)))
            })
            .clone()
    }

    fn start(&mut self, text: &str, percent: u32) -> std::io::Result<()> {
        let Some((voice, program)) = self.voice() else {
            return Ok(());
        };
        let mut child = voice
            .command(&program, percent)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let given = child
            .stdin
            .take()
            .map_or(Ok(()), |mut input| input.write_all(text.as_bytes()));
        self.reading = Some(child);
        given
    }
}

impl NarratorPort for SystemNarrator {
    fn adapter_name(&self) -> String {
        "the system's voices".to_owned()
    }

    fn state(&mut self) -> NarratorState {
        if self.voice().is_none() {
            let programs: Vec<&str> = Voice::all().iter().map(|voice| voice.program()).collect();
            return NarratorState::Failed(format!("there is no {} here", programs.join(" or ")));
        }
        match &self.problem {
            Some(problem) => NarratorState::Failed(problem.clone()),
            None => NarratorState::Ready,
        }
    }

    fn say(&mut self, text: &str, percent: u32) {
        self.hush();
        let text = plain(text);
        if text.trim().is_empty() {
            return;
        }
        let (slowest, fastest) = NARRATION_PERCENT;
        self.problem = self
            .start(&text, percent.clamp(slowest, fastest))
            .err()
            .map(|error| error.to_string());
    }

    fn is_speaking(&mut self) -> bool {
        let running = self
            .reading
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)));
        if !running {
            self.reading = None;
        }
        running
    }

    fn hush(&mut self) {
        let was_speaking = self.is_speaking();
        if let Some(mut child) = self.reading.take() {
            // It may have come to its end by itself; either way it is over.
            let _ = child.kill();
            let _ = child.wait();
        }
        // Speech Dispatcher goes on with what it was given until it is told.
        if was_speaking
            && let Some((Voice::Dispatcher, program)) = self.voice()
            && let Ok(mut stop) = Command::new(program)
                .arg("--stop")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        {
            let _ = stop.wait();
        }
    }
}

impl Drop for SystemNarrator {
    fn drop(&mut self) {
        self.hush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_conforms_whatever_the_machine_can_speak_with() {
        ow_conformance::check_narrator(&mut SystemNarrator::new())
            .into_result()
            .unwrap();
    }

    #[test]
    fn a_machine_with_no_voice_says_so_and_carries_on() {
        let mut narrator = SystemNarrator::new();
        narrator.voice = Some(None);
        assert!(matches!(narrator.state(), NarratorState::Failed(why) if !why.is_empty()));
        narrator.say("Settings", 100);
        assert!(!narrator.is_speaking());
    }

    #[test]
    fn speeds_go_from_a_third_to_three_times_the_usual() {
        assert_eq!(steps(100, 100), 0);
        assert_eq!(steps(300, 10), 10);
        assert_eq!(steps(33, 10), -10);
        assert_eq!(steps(150, 100), 37);
    }

    #[test]
    fn only_words_are_handed_over_and_never_too_many() {
        assert_eq!(plain("1\n2\u{0}3"), "1 2 3");
        assert_eq!(plain("!-!STOP all"), "-!STOP all");
        assert_eq!(plain("a [[volm 0]]"), "a [ volm 0]]");
        assert!(plain(&"é".repeat(READ_MOST)).len() <= READ_MOST);
    }
}
