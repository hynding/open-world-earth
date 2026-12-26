//! Log lines in the browser console.

use ow_port_telemetry::{Severity, SpanId, TelemetryPort};

/// Writes log lines at or above a chosen severity to the browser console
/// and drops everything else. Nothing leaves the page. Outside a browser
/// the lines are dropped too.
#[derive(Debug)]
pub struct ConsoleTelemetry {
    least: Severity,
    next_span: u64,
}

impl ConsoleTelemetry {
    /// Telemetry that prints lines of severity `least` and above.
    pub fn new(least: Severity) -> Self {
        Self {
            least,
            next_span: 0,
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

    fn gauge(&mut self, _name: &str, _value: f64) {}

    fn count(&mut self, _name: &str, _amount: u64) {}

    fn begin_span(&mut self, _name: &str) -> SpanId {
        self.next_span += 1;
        SpanId(self.next_span)
    }

    fn end_span(&mut self, _span: SpanId) {}

    fn frame_mark(&mut self) {}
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
