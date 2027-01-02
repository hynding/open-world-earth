//! Log lines on standard error.

use ow_port_telemetry::{Severity, SpanId, TelemetryPort};
use std::io::Write;

/// Writes log lines at or above a chosen severity to standard error and
/// drops everything else. Nothing leaves the machine.
#[derive(Debug)]
pub struct StderrTelemetry {
    least: Severity,
    next_span: u64,
}

impl StderrTelemetry {
    /// Telemetry that prints lines of severity `least` and above.
    pub fn new(least: Severity) -> Self {
        Self {
            least,
            next_span: 0,
        }
    }
}

impl TelemetryPort for StderrTelemetry {
    fn log(&mut self, severity: Severity, subject: &str, message: &str) {
        if severity < self.least {
            return;
        }
        let label = match severity {
            Severity::Debug => "debug",
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
        // Standard error being closed is no reason to stop the application.
        let _ = writeln!(std::io::stderr(), "[{label}] {subject}: {message}");
    }

    fn gauge(&mut self, _name: &str, _value: f64) {}

    fn count(&mut self, _name: &str, _amount: u64) {}

    fn begin_span(&mut self, _name: &str) -> SpanId {
        self.next_span += 1;
        SpanId(self.next_span)
    }

    fn end_span(&mut self, _span: SpanId) {}

    fn frame_mark(&mut self) {}
}
