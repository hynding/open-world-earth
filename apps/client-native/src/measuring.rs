//! Measuring a run from its beginning to its end: how fast it was, and what it was like from
//! minute to minute.

use earth_platform_native::{Timings, memory_used_bytes};
use ow_port_platform::{FrameControl, FrameHandler};
use ow_speed::{Measured, SoakLog, SoakMinute, SpeedRecord};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::time::Instant;

/// A minute of the world, in seconds.
const MINUTE_S: f64 = 60.0;
/// How often the program's memory is looked up, in seconds of the world.
const MEMORY_EVERY_S: f64 = 1.0;
/// The gauge of it, in megabytes.
const MEMORY: &str = "memory.megabytes";
/// The span from the beginning of one frame to that of the next.
const FRAME: &str = "frame.whole";

/// What is to be measured, and where it goes.
#[derive(Debug, Clone, Default)]
pub(crate) struct Plan {
    /// What the run is called.
    pub(crate) name: String,
    /// What it runs on and how it draws.
    pub(crate) machine: String,
    /// When measuring begins, in seconds of the world.
    pub(crate) from_s: f64,
    /// When the run ends, if it does by itself.
    pub(crate) ends_s: Option<f64>,
    /// The file a record of its speed is added to.
    pub(crate) speed_path: Option<String>,
    /// The file each minute is written to.
    pub(crate) soak_path: Option<String>,
}

/// A session that is measured.
pub(crate) struct Measuring {
    session: Box<dyn FrameHandler>,
    halves: Vec<Timings>,
    plan: Plan,
    /// How much time has passed in the world, in seconds.
    passed_s: f64,
    is_measured: bool,
    last_frame: Option<Instant>,
    since_memory_s: f64,
    /// What neither half of the session knows of itself.
    own: Measured,
    began: Instant,
    /// How many minutes are written, and how long the frames of this one took, in seconds.
    minutes: u32,
    minute_frames: u32,
    minute_work_s: f64,
    minute_most_s: f64,
}

/// Something went wrong with a file: that is said, and the run goes on.
fn tell(problem: &str) {
    let _ = writeln!(std::io::stderr(), "{problem}");
}

impl Measuring {
    pub(crate) fn new(session: Box<dyn FrameHandler>, halves: Vec<Timings>, plan: Plan) -> Self {
        if let Some(path) = &plan.soak_path
            && let Err(error) = std::fs::write(path, SoakLog::HEAD_LINE)
        {
            tell(&format!("the minutes are not written to {path}: {error}"));
        }
        Self {
            session,
            halves,
            plan,
            passed_s: 0.0,
            is_measured: false,
            last_frame: None,
            since_memory_s: f64::INFINITY,
            own: Measured::default(),
            began: Instant::now(),
            minutes: 0,
            minute_frames: 0,
            minute_work_s: 0.0,
            minute_most_s: 0.0,
        }
    }

    /// Writes down what the minute that is over was like.
    fn end_minute(&mut self) {
        self.minutes += 1;
        let Some(path) = &self.plan.soak_path else {
            return;
        };
        let mut values = BTreeMap::new();
        for recent in self.halves.iter().map(Timings::recent) {
            values.extend(recent.gauges.iter().cloned());
        }
        if let Some(bytes) = memory_used_bytes() {
            values.insert(MEMORY.to_owned(), bytes as f64 / 1e6);
        }
        let frames = f64::from(self.minute_frames.max(1));
        values.insert("frame.ms".to_owned(), self.minute_work_s * 1_000.0 / frames);
        values.insert("frame.most_ms".to_owned(), self.minute_most_s * 1_000.0);
        let line = SoakMinute {
            minute: self.minutes,
            values,
        }
        .line();
        let file = OpenOptions::new().append(true).open(path);
        if let Err(error) = file.and_then(|mut file| file.write_all(line.as_bytes())) {
            tell(&format!("a minute was not written to {path}: {error}"));
        }
        (self.minute_frames, self.minute_work_s, self.minute_most_s) = (0, 0.0, 0.0);
    }

    fn write_record(&self) {
        let Some(path) = &self.plan.speed_path else {
            return;
        };
        let mut halves: Vec<Measured> = self.halves.iter().map(Timings::measured).collect();
        halves.push(self.own.clone());
        let record = SpeedRecord::new(
            earth_composition::BUILD,
            &self.plan.machine,
            &self.plan.name,
            &halves.iter().collect::<Vec<_>>(),
        );
        let file = OpenOptions::new().create(true).append(true).open(path);
        match file.and_then(|mut file| file.write_all(record.to_text().as_bytes())) {
            Ok(()) => tell(&format!("speed: added {} to {path}", self.plan.name)),
            Err(error) => tell(&format!("the speed was not written to {path}: {error}")),
        }
    }
}

impl FrameHandler for Measuring {
    fn frame(&mut self, elapsed_seconds: f64) -> FrameControl {
        if !self.is_measured && self.passed_s >= self.plan.from_s {
            self.is_measured = true;
            for half in &self.halves {
                half.begin_anew();
            }
            self.last_frame = None;
        }
        let begins = Instant::now();
        if let Some(last) = self.last_frame.replace(begins)
            && self.is_measured
        {
            let whole_ms = begins.duration_since(last).as_secs_f64() * 1_000.0;
            self.own.span(FRAME, whole_ms, self.passed_s);
        }
        let control = self.session.frame(elapsed_seconds);
        let work_s = begins.elapsed().as_secs_f64();
        self.minute_frames += 1;
        self.minute_work_s += work_s;
        self.minute_most_s = self.minute_most_s.max(work_s);
        self.passed_s += elapsed_seconds.max(0.0);
        self.since_memory_s += elapsed_seconds.max(0.0);
        if self.is_measured && self.since_memory_s >= MEMORY_EVERY_S {
            self.since_memory_s = 0.0;
            if let Some(bytes) = memory_used_bytes() {
                self.own.gauge(MEMORY, bytes as f64 / 1e6, self.passed_s);
            }
        }
        if self.passed_s >= f64::from(self.minutes + 1) * MINUTE_S {
            self.end_minute();
        }
        match self.plan.ends_s {
            Some(ends_s) if self.passed_s >= ends_s => FrameControl::Exit,
            _ => control,
        }
    }
}

impl Drop for Measuring {
    fn drop(&mut self) {
        self.write_record();
        if self.plan.soak_path.is_some() {
            tell(&format!(
                "soak: {:.0} minutes of the world in {:.0} of the clock",
                self.passed_s / MINUTE_S,
                self.began.elapsed().as_secs_f64() / MINUTE_S
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use earth_platform_native::{StderrTelemetry, TimedTelemetry};
    use ow_port_telemetry::{Severity, TelemetryPort};
    use ow_speed::read_records;

    struct Session(TimedTelemetry);

    impl FrameHandler for Session {
        fn frame(&mut self, _: f64) -> FrameControl {
            self.0.gauge("held", 3.0);
            self.0.frame_mark();
            FrameControl::Continue
        }
    }

    #[test]
    fn a_run_ends_by_itself_and_leaves_what_it_was_like() {
        let file = |name: &str| {
            let name = format!("earth-measuring-{name}-{}", std::process::id());
            let path = std::env::temp_dir().join(name);
            path.to_str().unwrap().to_owned()
        };
        let (speed, soak) = (file("speed"), file("soak"));
        let log = Box::new(StderrTelemetry::new(Severity::Error));
        let telemetry = TimedTelemetry::new(log);
        let halves = vec![telemetry.timings().unwrap()];
        let plan = Plan {
            name: "a way".to_owned(),
            machine: "a test".to_owned(),
            from_s: 10.0,
            ends_s: Some(125.0),
            speed_path: Some(speed.clone()),
            soak_path: Some(soak.clone()),
        };
        let mut measuring = Measuring::new(Box::new(Session(telemetry)), halves, plan);
        let mut frames = 1;
        while measuring.frame(0.5) == FrameControl::Continue {
            frames += 1;
        }
        assert_eq!(frames, 250);
        drop(measuring);
        let records = read_records(&std::fs::read_to_string(&speed).unwrap()).unwrap();
        assert_eq!(records[0].run, "a way");
        assert_eq!(records[0].gauges["held"].count, 230);
        assert_eq!(records[0].spans[FRAME].count, 229);
        let log = SoakLog::read(&std::fs::read_to_string(&soak).unwrap()).unwrap();
        assert_eq!(log.minutes.len(), 2);
        assert!(log.minutes[1].values.contains_key("frame.ms"));
        std::fs::remove_file(speed).unwrap();
        std::fs::remove_file(soak).unwrap();
    }
}
