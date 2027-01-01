//! How the page is doing, and what is kept of it when it stops at a fault.

use crate::KeptStorage;
use ow_port_platform::{DevicePort, FAULT_NAME, MAX_NOTE_BYTES, Power, Vitals};
use ow_port_storage::StoragePort;
use std::sync::{Mutex, PoisonError};

/// What the game did last. A page has one game, and a fault is told of from a place that
/// knows nothing of it.
static DOING: Mutex<String> = Mutex::new(String::new());

/// What a browser's answer about its battery means: how full it is while it is run down, or
/// less than nothing while it is not.
fn power_of(answer: Option<f64>) -> Power {
    match answer {
        Some(charge) if charge < 0.0 => Power::Mains,
        Some(charge) if charge <= 1.0 => Power::Battery {
            charge: charge as f32,
        },
        _ => Power::Unknown,
    }
}

/// Watches the page. Outside a browser it knows nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct WebDevice;

impl DevicePort for WebDevice {
    fn vitals(&mut self) -> Vitals {
        #[cfg(target_arch = "wasm32")]
        let (memory_used_bytes, battery) = (
            Some(crate::browser::memory_bytes()),
            crate::browser::battery_now(),
        );
        #[cfg(not(target_arch = "wasm32"))]
        let (memory_used_bytes, battery) = (None, None);
        Vitals {
            memory_used_bytes,
            power: power_of(battery),
        }
    }

    fn note(&mut self, doing: &str) {
        let end = doing.floor_char_boundary(MAX_NOTE_BYTES);
        let mut kept = DOING.lock().unwrap_or_else(PoisonError::into_inner);
        doing.get(..end).unwrap_or_default().clone_into(&mut kept);
    }
}

/// Keeps the report of a stop in the browser, for the next start to offer to the player.
/// `why` is what the fault had to say, and `version` which program it was. Nothing is sent.
pub fn keep_stop_report(why: &str, version: &str) {
    keep_report(&mut KeptStorage::new(), why, version);
}

fn keep_report(store: &mut dyn StoragePort, why: &str, version: &str) {
    // A fault in the middle of a note holds it.
    let doing = DOING
        .try_lock()
        .map(|doing| doing.clone())
        .unwrap_or_default();
    let report = format!("{why}\n\nWhat the game did last:\nversion: {version}\n{doing}");
    store.write(FAULT_NAME, report.into_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_says_how_full_or_that_it_is_plugged_in() {
        assert_eq!(power_of(None), Power::Unknown);
        assert_eq!(power_of(Some(f64::NAN)), Power::Unknown);
        assert_eq!(power_of(Some(-1.0)), Power::Mains);
        assert_eq!(power_of(Some(0.25)), Power::Battery { charge: 0.25 });
    }

    #[test]
    fn a_stop_is_kept_with_what_the_game_did() {
        ow_conformance::check_device(&mut WebDevice)
            .into_result()
            .unwrap();
        WebDevice.note("doing: Walking\n");
        let mut store = KeptStorage::new();
        keep_report(&mut store, "fault at a.rs:3", "1");
        store.poll();
        store.read(FAULT_NAME);
        let bytes = store.poll().remove(0).result.unwrap();
        let text = String::from_utf8(bytes).unwrap();
        for part in ["fault at a.rs:3", "version: 1", "doing: Walking"] {
            assert!(text.contains(part), "{part} in {text}");
        }
    }
}
