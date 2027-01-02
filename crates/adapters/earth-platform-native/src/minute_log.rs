//! A log of what a long run was like, minute by minute.

use crate::{Timings, memory_used_bytes};
use ow_speed::{SoakLog, SoakMinute};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;

/// A minute of the world, in seconds.
const MINUTE_S: f64 = 60.0;

/// Writes a line for each minute of a run: what memory the program takes, how long its frames
/// took, how much there was of everything and, where that is asked for, how long each part of
/// a frame took. `earth-speed soak` says of such a file whether anything grew.
pub struct MinuteLog {
    path: String,
    halves: Vec<Timings>,
    with_parts: bool,
    /// How long each part took in all, in milliseconds, when the last line was written.
    parts_ms: BTreeMap<String, f64>,
    passed_s: f64,
    minutes: u32,
    frames: u32,
    work_s: f64,
    most_s: f64,
}

impl MinuteLog {
    /// A log in the file at `path`, which is begun anew, of what `halves` of the program
    /// measure. A file that cannot be written is told of on standard error each time.
    pub fn begin(path: &str, halves: Vec<Timings>) -> Self {
        if let Err(error) = std::fs::write(path, SoakLog::HEAD_LINE) {
            tell(&format!("the minutes are not written to {path}: {error}"));
        }
        Self {
            path: path.to_owned(),
            halves,
            with_parts: false,
            parts_ms: BTreeMap::new(),
            passed_s: 0.0,
            minutes: 0,
            frames: 0,
            work_s: 0.0,
            most_s: 0.0,
        }
    }

    /// Has the log say as well how long each part of a frame took in the mean.
    #[must_use]
    pub fn with_parts(mut self) -> Self {
        self.with_parts = true;
        self
    }

    /// Takes in one frame: how much time it stands for and how long it took, both in seconds.
    pub fn frame(&mut self, elapsed_s: f64, work_s: f64) {
        self.frames += 1;
        self.work_s += work_s;
        self.most_s = self.most_s.max(work_s);
        self.passed_s += elapsed_s.max(0.0);
        if self.passed_s >= f64::from(self.minutes + 1) * MINUTE_S {
            self.end_minute();
        }
    }

    fn end_minute(&mut self) {
        self.minutes += 1;
        let frames = f64::from(self.frames.max(1));
        let mut values = BTreeMap::new();
        for measured in self.halves.iter().map(Timings::measured) {
            let gauges = measured.gauges.iter();
            values.extend(gauges.map(|(name, spread)| (name.clone(), spread.last())));
            if !self.with_parts {
                continue;
            }
            for (name, spread) in &measured.spans {
                let all_ms = spread.mean() * spread.count() as f64;
                let before_ms = self.parts_ms.insert(name.clone(), all_ms).unwrap_or(0.0);
                values.insert(format!("ms.{name}"), (all_ms - before_ms).max(0.0) / frames);
            }
        }
        if let Some(bytes) = memory_used_bytes() {
            values.insert("memory.megabytes".to_owned(), bytes as f64 / 1e6);
        }
        values.insert("frame.ms".to_owned(), self.work_s * 1_000.0 / frames);
        values.insert("frame.most_ms".to_owned(), self.most_s * 1_000.0);
        let line = SoakMinute {
            minute: self.minutes,
            values,
        }
        .line();
        let file = OpenOptions::new().append(true).open(&self.path);
        if let Err(error) = file.and_then(|mut file| file.write_all(line.as_bytes())) {
            let path = &self.path;
            tell(&format!("a minute was not written to {path}: {error}"));
        }
        (self.frames, self.work_s, self.most_s) = (0, 0.0, 0.0);
    }
}

/// Something went wrong with a file: that is said, and the run goes on.
fn tell(problem: &str) {
    let _ = writeln!(std::io::stderr(), "{problem}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StderrTelemetry, TimedTelemetry};
    use ow_port_telemetry::{Severity, TelemetryPort};

    #[test]
    fn each_minute_is_a_line_with_what_was_there_and_what_took_how_long() {
        let path = std::env::temp_dir().join(format!("earth-minutes-{}", std::process::id()));
        let path = path.to_str().unwrap().to_owned();
        let quiet = Box::new(StderrTelemetry::new(Severity::Error));
        let mut telemetry = TimedTelemetry::new(quiet);
        let halves = vec![telemetry.timings().unwrap()];
        let mut log = MinuteLog::begin(&path, halves).with_parts();
        for second in 0..130 {
            telemetry.gauge("held", f64::from(second));
            let span = telemetry.begin_span("town");
            telemetry.end_span(span);
            log.frame(1.0, 0.002);
        }
        let log = SoakLog::read(&std::fs::read_to_string(&path).unwrap()).unwrap();
        std::fs::remove_file(path).unwrap();
        let [first, second] = log.minutes.as_slice() else {
            panic!("{log:?}");
        };
        assert_eq!((first.values["held"], second.values["held"]), (59.0, 119.0));
        assert_eq!(first.values["frame.ms"], 2.0);
        assert!(first.values["ms.town"] < 1.0 && first.values["memory.megabytes"] > 0.0);
    }
}
