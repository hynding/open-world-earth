//! Log lines in the browser console, and how long the parts of a frame take.

use ow_port_telemetry::{Severity, SpanId, TelemetryPort};
use ow_speed::{Measured, Recent, Watch};
use std::sync::Arc;

/// Writes log lines at or above a chosen severity to the browser console
/// and drops everything else. Nothing leaves the page. Outside a browser
/// the lines are dropped too. Spans and gauges are measured while the game asks for it.
pub struct ConsoleTelemetry {
    least: Severity,
    next_span: u64,
    watched: Option<Watch>,
}

/// Seconds since the page began. Nothing measures outside a browser.
fn now_s() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        crate::browser::clock_ms() / 1_000.0
    }
    #[cfg(not(target_arch = "wasm32"))]
    0.0
}

impl ConsoleTelemetry {
    /// Telemetry that prints lines of severity `least` and above.
    pub fn new(least: Severity) -> Self {
        Self {
            least,
            next_span: 0,
            watched: None,
        }
    }
}

impl TelemetryPort for ConsoleTelemetry {
    fn log(&mut self, severity: Severity, subject: &str, message: &str) {
        if severity < self.least {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        crate::browser::console_log(severity, &format!("{subject}: {message}"));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (subject, message);
        }
    }

    fn gauge(&mut self, name: &str, value: f64) {
        if let Some(watch) = &mut self.watched {
            watch.gauge(name, value, now_s());
        }
    }

    fn count(&mut self, name: &str, amount: u64) {
        if let Some(watch) = &mut self.watched {
            watch.count(name, amount);
        }
    }

    fn begin_span(&mut self, name: &str) -> SpanId {
        self.next_span += 1;
        if let Some(watch) = &mut self.watched {
            watch.begin_span(self.next_span, name, now_s());
        }
        SpanId(self.next_span)
    }

    fn end_span(&mut self, span: SpanId) {
        if let Some(watch) = &mut self.watched {
            watch.end_span(span.0, now_s());
        }
    }

    fn frame_mark(&mut self) {
        if let Some(watch) = &mut self.watched {
            watch.frame_mark(now_s());
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_telemetry_passes_the_telemetry_checks() {
        ow_conformance::check_telemetry(&mut ConsoleTelemetry::new(Severity::Info))
            .into_result()
            .unwrap();
    }
}
