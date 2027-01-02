//! How long the parts of a frame take.

use ow_port_telemetry::{Severity, SpanId, TelemetryPort};
use ow_speed::{Measured, Recent, Watch};
use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// A look at what a [`TimedTelemetry`] has measured, which outlives it.
#[derive(Clone)]
pub struct Timings(Arc<Mutex<Watch>>);

impl Timings {
    /// What has been measured so far as a table: for every span and gauge
    /// how many times it was seen, its mean, the values that half, 95 % and
    /// 99 % of the times were no larger than, the largest, and how many
    /// seconds after measuring began the largest was seen.
    pub fn table(&self, title: &str) -> String {
        self.read(|watch| watch.measured().table(title))
    }

    /// All that has been measured so far.
    pub fn measured(&self) -> Measured {
        self.read(|watch| watch.measured().clone())
    }

    /// Has measuring begin anew.
    pub fn begin_anew(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Watch::new();
    }

    /// What the last second was like.
    pub fn recent(&self) -> Arc<Recent> {
        self.read(Watch::recent)
    }

    fn read<T>(&self, look: impl FnOnce(&Watch) -> T) -> T {
        look(&self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Measures every span and gauge and passes log lines on to another
/// telemetry adapter. It measures from its beginning to its end where that was asked for,
/// and for the game while the game wants it. The rest of the time a span costs nothing.
pub struct TimedTelemetry {
    log: Box<dyn TelemetryPort>,
    /// What is measured from beginning to end.
    timings: Option<Timings>,
    /// What is measured for the game.
    watched: Option<Watch>,
    next_span: u64,
    began: Instant,
}

impl TimedTelemetry {
    /// Telemetry that measures from now on, and writes its log lines with `log`.
    pub fn new(log: Box<dyn TelemetryPort>) -> Self {
        Self {
            timings: Some(Timings(Arc::default())),
            ..Self::when_watched(log)
        }
    }

    /// Telemetry that measures only while the game asks for it.
    pub fn when_watched(log: Box<dyn TelemetryPort>) -> Self {
        Self {
            log,
            timings: None,
            watched: None,
            next_span: 0,
            began: Instant::now(),
        }
    }

    /// What is measured from beginning to end, to be read at any time. Nothing where that was
    /// not asked for.
    pub fn timings(&self) -> Option<Timings> {
        self.timings.clone()
    }

    /// Tells every watch there is of something that happens now.
    fn tell(&mut self, what: impl Fn(&mut Watch, f64)) {
        if self.timings.is_none() && self.watched.is_none() {
            return;
        }
        let now_s = self.began.elapsed().as_secs_f64();
        if let Some(timings) = &self.timings {
            what(
                &mut timings.0.lock().unwrap_or_else(PoisonError::into_inner),
                now_s,
            );
        }
        if let Some(watched) = &mut self.watched {
            what(watched, now_s);
        }
    }
}

impl TelemetryPort for TimedTelemetry {
    fn log(&mut self, severity: Severity, subject: &str, message: &str) {
        self.log.log(severity, subject, message);
    }

    fn gauge(&mut self, name: &str, value: f64) {
        self.tell(|watch, now_s| watch.gauge(name, value, now_s));
    }

    fn count(&mut self, name: &str, amount: u64) {
        self.tell(|watch, _| watch.count(name, amount));
    }

    fn begin_span(&mut self, name: &str) -> SpanId {
        self.next_span += 1;
        let id = self.next_span;
        self.tell(|watch, now_s| watch.begin_span(id, name, now_s));
        SpanId(id)
    }

    fn end_span(&mut self, span: SpanId) {
        self.tell(|watch, now_s| watch.end_span(span.0, now_s));
    }

    fn frame_mark(&mut self) {
        self.log.frame_mark();
        self.tell(Watch::frame_mark);
    }

    fn watch(&mut self, is_on: bool) {
        if is_on != self.watched.is_some() {
            self.watched = is_on.then(Watch::new);
        }
    }

    fn recent(&self) -> Arc<Recent> {
        self.watched
            .as_ref()
            .map_or_else(Arc::default, Watch::recent)
    }

    fn measured(&self) -> Measured {
        let watched = self.watched.as_ref();
        watched.map_or_else(Measured::default, |watch| watch.measured().clone())
    }
}

/// Writes a table of timings to standard error.
pub fn print_timings(timings: &Timings, title: &str) {
    // Standard error being closed is no reason to fail on the way out.
    let _ = write!(std::io::stderr(), "{}", timings.table(title));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StderrTelemetry;

    #[test]
    fn spans_gauges_and_totals_end_up_in_the_table() {
        let mut telemetry = TimedTelemetry::new(Box::new(StderrTelemetry::new(Severity::Error)));
        let timings = telemetry.timings().unwrap();
        let outer = telemetry.begin_span("outer");
        let inner = telemetry.begin_span("inner");
        telemetry.end_span(inner);
        telemetry.end_span(inner);
        telemetry.end_span(outer);
        telemetry.gauge("held", 7.0);
        telemetry.count("fetched", 2);
        telemetry.count("fetched", 3);
        drop(telemetry);
        let table = timings.table("one frame");
        for part in ["one frame", "outer ms", "inner ms", "held", "7.000", "5"] {
            assert!(table.contains(part), "{part} in {table}");
        }
        assert_eq!(table.lines().count(), 5);
        timings.begin_anew();
        assert!(timings.measured().spans.is_empty());
    }

    #[test]
    fn what_the_game_watches_is_apart_from_what_was_asked_for() {
        let log = || Box::new(StderrTelemetry::new(Severity::Error));
        let mut telemetry = TimedTelemetry::when_watched(log());
        assert!(telemetry.timings().is_none());
        telemetry.gauge("held", 1.0);
        telemetry.watch(true);
        telemetry.gauge("held", 2.0);
        assert_eq!(telemetry.measured().gauges["held"].count(), 1);

        let mut telemetry = TimedTelemetry::new(log());
        telemetry.gauge("held", 1.0);
        telemetry.watch(true);
        telemetry.gauge("held", 2.0);
        telemetry.watch(false);
        assert!(telemetry.measured().gauges.is_empty());
        let all = telemetry.timings().unwrap().measured();
        assert_eq!(all.gauges["held"].count(), 2);
    }
}
