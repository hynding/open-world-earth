//! How long the parts of a frame take.

use ow_port_telemetry::{Severity, SpanId, TelemetryPort};
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// Each bucket of a [`Spread`] begins this many times further out than the
/// one before, so a percentile read from it is right to within 2 %.
const BUCKET_RATIO: f64 = 1.02;
/// Everything up to this is counted in the first bucket.
const LEAST: f64 = 1e-4;
/// How many buckets there are: enough to reach past 1e9.
const BUCKETS: usize = 1_520;

/// How a value was spread over all the times it was seen, in little memory
/// however long the session.
#[derive(Debug, Clone)]
struct Spread {
    buckets: Vec<u32>,
    count: u64,
    sum: f64,
    most: f64,
    /// When the largest was seen, in seconds since measuring began.
    most_at_s: f64,
}

impl Spread {
    fn new() -> Self {
        Self {
            buckets: vec![0; BUCKETS],
            count: 0,
            sum: 0.0,
            most: 0.0,
            most_at_s: 0.0,
        }
    }

    fn add(&mut self, value: f64, at_s: f64) {
        if !value.is_finite() {
            return;
        }
        let steps = (value.max(LEAST) / LEAST).ln() / BUCKET_RATIO.ln();
        let at = (steps as usize).min(BUCKETS - 1);
        if let Some(bucket) = self.buckets.get_mut(at) {
            *bucket = bucket.saturating_add(1);
        }
        self.count += 1;
        self.sum += value;
        if value > self.most {
            self.most = value;
            self.most_at_s = at_s;
        }
    }

    fn mean(&self) -> f64 {
        self.sum / (self.count.max(1) as f64)
    }

    /// The value that `share` of all those seen are no larger than.
    fn at_share(&self, share: f64) -> f64 {
        let wanted = (self.count as f64 * share).ceil() as u64;
        let mut seen = 0;
        for (index, bucket) in self.buckets.iter().enumerate() {
            seen += u64::from(*bucket);
            if seen >= wanted {
                return (LEAST * BUCKET_RATIO.powf(index as f64 + 1.0)).min(self.most);
            }
        }
        self.most
    }
}

/// What has been measured so far.
#[derive(Debug, Default)]
struct Measured {
    /// How long each span took, in milliseconds, by its name.
    spans: BTreeMap<String, Spread>,
    /// The values of each gauge, by its name.
    gauges: BTreeMap<String, Spread>,
    /// The running totals, by their names.
    totals: BTreeMap<String, u64>,
}

impl Measured {
    fn table(&self, title: &str) -> String {
        let mut text = format!(
            "{title:<34}{:>9}{:>10}{:>10}{:>10}{:>10}{:>10}{:>8}\n",
            "times", "mean", "half", "95%", "99%", "most", "at s"
        );
        let spans = self
            .spans
            .iter()
            .map(|(name, spread)| (name, " ms", spread));
        let gauges = self.gauges.iter().map(|(name, spread)| (name, "", spread));
        for (name, unit, spread) in spans.chain(gauges) {
            text.push_str(&format!(
                "{:<34}{:>9}{:>10.3}{:>10.3}{:>10.3}{:>10.3}{:>10.3}{:>8.1}\n",
                format!("  {name}{unit}"),
                spread.count,
                spread.mean(),
                spread.at_share(0.5),
                spread.at_share(0.95),
                spread.at_share(0.99),
                spread.most,
                spread.most_at_s
            ));
        }
        for (name, total) in &self.totals {
            text.push_str(&format!("{:<34}{total:>9}\n", format!("  {name}")));
        }
        text
    }
}

/// A look at what a [`TimedTelemetry`] has measured, which outlives it.
#[derive(Debug, Clone)]
pub struct Timings(Arc<Mutex<Measured>>);

impl Timings {
    /// What has been measured so far as a table: for every span and gauge
    /// how many times it was seen, its mean, the values that half, 95 % and
    /// 99 % of the times were no larger than, the largest, and how many
    /// seconds after measuring began the largest was seen.
    pub fn table(&self, title: &str) -> String {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .table(title)
    }
}

/// Measures every span and gauge and passes log lines on to another
/// telemetry adapter.
pub struct TimedTelemetry {
    log: Box<dyn TelemetryPort>,
    measured: Timings,
    open: Vec<(SpanId, String, Instant)>,
    next_span: u64,
    began: Instant,
}

impl TimedTelemetry {
    /// Telemetry that measures, and writes its log lines with `log`.
    pub fn new(log: Box<dyn TelemetryPort>) -> Self {
        Self {
            log,
            measured: Timings(Arc::new(Mutex::new(Measured::default()))),
            open: Vec::new(),
            next_span: 0,
            began: Instant::now(),
        }
    }

    /// What is measured from now on, to be read at any time.
    pub fn timings(&self) -> Timings {
        self.measured.clone()
    }

    fn measure(&self, change: impl FnOnce(&mut Measured)) {
        change(
            &mut self
                .measured
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

fn add_to(spreads: &mut BTreeMap<String, Spread>, name: &str, value: f64, at_s: f64) {
    match spreads.get_mut(name) {
        Some(spread) => spread.add(value, at_s),
        None => {
            let mut spread = Spread::new();
            spread.add(value, at_s);
            spreads.insert(name.to_owned(), spread);
        }
    }
}

impl TelemetryPort for TimedTelemetry {
    fn log(&mut self, severity: Severity, subject: &str, message: &str) {
        self.log.log(severity, subject, message);
    }

    fn gauge(&mut self, name: &str, value: f64) {
        let at_s = self.began.elapsed().as_secs_f64();
        self.measure(|measured| add_to(&mut measured.gauges, name, value, at_s));
    }

    fn count(&mut self, name: &str, amount: u64) {
        self.measure(|measured| match measured.totals.get_mut(name) {
            Some(total) => *total = total.saturating_add(amount),
            None => {
                measured.totals.insert(name.to_owned(), amount);
            }
        });
    }

    fn begin_span(&mut self, name: &str) -> SpanId {
        self.next_span += 1;
        let id = SpanId(self.next_span);
        self.open.push((id, name.to_owned(), Instant::now()));
        id
    }

    fn end_span(&mut self, span: SpanId) {
        // A span that is not open was closed before.
        let Some(at) = self.open.iter().rposition(|(id, _, _)| *id == span) else {
            return;
        };
        let (_, name, since) = self.open.remove(at);
        let milliseconds = since.elapsed().as_secs_f64() * 1_000.0;
        let at_s = since.duration_since(self.began).as_secs_f64();
        self.measure(|measured| add_to(&mut measured.spans, &name, milliseconds, at_s));
    }

    fn frame_mark(&mut self) {
        self.log.frame_mark();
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
    fn a_spread_gives_its_mean_its_shares_and_its_most() {
        let mut spread = Spread::new();
        for value in 1..=1_000 {
            spread.add(f64::from(value), f64::from(value) * 0.5);
        }
        spread.add(f64::NAN, 0.0);
        assert_eq!(spread.most_at_s, 500.0);
        assert_eq!(spread.count, 1_000);
        assert!((spread.mean() - 500.5).abs() < 1e-9);
        for (share, value) in [(0.5, 500.0), (0.95, 950.0), (0.99, 990.0)] {
            let read = spread.at_share(share);
            assert!((read / value - 1.0).abs() < 0.021, "{share}: {read}");
        }
        assert_eq!(spread.at_share(1.0), 1_000.0);
        assert_eq!(Spread::new().at_share(0.5), 0.0);
    }

    #[test]
    fn spans_gauges_and_totals_end_up_in_the_table() {
        let mut telemetry = TimedTelemetry::new(Box::new(StderrTelemetry::new(Severity::Error)));
        let timings = telemetry.timings();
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
    }
}
