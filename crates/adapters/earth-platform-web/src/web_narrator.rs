//! The narrator port implemented with the browser's own voices.

#[cfg(target_arch = "wasm32")]
use crate::browser;
use ow_port_voice::{NARRATION_PERCENT, NarratorPort, NarratorState};

/// Reads text aloud with the voices the browser has. Some browsers say
/// nothing until the player has pressed something on the page. Outside a
/// browser it is silent and says so.
#[derive(Debug, Clone, Copy, Default)]
pub struct WebNarrator;

#[cfg(not(target_arch = "wasm32"))]
mod browser {
    //! What there is of a browser outside one.
    pub(super) fn can_narrate() -> bool {
        false
    }
    pub(super) fn narrate(_text: &str, _times: f64, _language: &str) {}
    pub(super) fn is_narrating() -> bool {
        false
    }
    pub(super) fn stop_narrating() {}
}

impl NarratorPort for WebNarrator {
    fn adapter_name(&self) -> String {
        "browser voices".to_owned()
    }

    fn state(&mut self) -> NarratorState {
        if browser::can_narrate() {
            NarratorState::Ready
        } else {
            NarratorState::Failed("this browser has no voices".to_owned())
        }
    }

    fn say(&mut self, text: &str, percent: u32, language: &str) {
        let (slowest, fastest) = NARRATION_PERCENT;
        browser::narrate(
            text,
            f64::from(percent.clamp(slowest, fastest)) / 100.0,
            language,
        );
    }

    fn is_speaking(&mut self) -> bool {
        browser::is_narrating()
    }

    fn hush(&mut self) {
        browser::stop_narrating();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browser_narrator_passes_the_checks() {
        ow_conformance::check_narrator(&mut WebNarrator)
            .into_result()
            .unwrap();
    }
}
