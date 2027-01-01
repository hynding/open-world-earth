//! How this computer is doing: the program's memory, and its battery.

use crate::stop_report::Notes;
use ow_port_platform::{DevicePort, Power, Vitals};
use starship_battery::units::ratio::ratio;
use starship_battery::{Batteries, Manager, State};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// How often the computer is asked, in seconds. Some take tens of milliseconds to answer about
/// their battery, so it is done beside the frames.
const ASKED_EVERY: Duration = Duration::from_secs(1);
/// Of how many of those times the battery is asked about: it hardly changes.
const BATTERY_EVERY: u32 = 5;

/// What the program takes of main memory, in bytes, where the system says.
pub fn memory_used_bytes() -> Option<u64> {
    memory_stats::memory_stats().map(|stats| stats.physical_mem as u64)
}

/// What is known of batteries, as one answer for all of them. A computer runs down its
/// battery if any of them is emptied, and has as much left as they have in the mean.
fn power_of(batteries: impl Iterator<Item = (State, f32)>) -> Power {
    let (mut count, mut charge, mut is_emptied) = (0_u8, 0.0, false);
    for (state, share) in batteries.filter(|(_, share)| share.is_finite()).take(16) {
        count += 1;
        charge += share;
        is_emptied |= matches!(state, State::Discharging | State::Empty);
    }
    match (count, is_emptied) {
        (0, _) => Power::Unknown,
        (_, false) => Power::Mains,
        (count, true) => Power::Battery {
            charge: (charge / f32::from(count)).clamp(0.0, 1.0),
        },
    }
}

/// What the computer lives on. One that has no battery does not say so.
fn power(manager: &Manager) -> Power {
    let batteries = manager.batteries().into_iter().flat_map(Batteries::flatten);
    power_of(batteries.map(|battery| (battery.state(), battery.state_of_charge().get::<ratio>())))
}

/// Watches this computer from a thread of its own, which ends with it.
pub struct DeviceWatch {
    vitals: Arc<Mutex<Vitals>>,
    notes: Option<Notes>,
}

impl DeviceWatch {
    /// Begins to watch. What the game says of itself goes to `notes`, if there are any.
    pub fn new(notes: Option<Notes>) -> Self {
        let vitals = Arc::new(Mutex::new(Vitals {
            memory_used_bytes: memory_used_bytes(),
            power: Power::Unknown,
        }));
        let told = Arc::downgrade(&vitals);
        // Without the thread nothing more is known, which is no reason not to play.
        let _ = thread::Builder::new()
            .name("device-watch".to_owned())
            .spawn(move || {
                let manager = Manager::new().ok();
                let mut known = Power::Unknown;
                let mut round = 0_u32;
                while let Some(vitals) = told.upgrade() {
                    if round.is_multiple_of(BATTERY_EVERY) {
                        known = manager.as_ref().map_or(Power::Unknown, power);
                    }
                    round = round.wrapping_add(1);
                    *vitals.lock().unwrap_or_else(PoisonError::into_inner) = Vitals {
                        memory_used_bytes: memory_used_bytes(),
                        power: known,
                    };
                    drop(vitals);
                    thread::sleep(ASKED_EVERY);
                }
            });
        Self { vitals, notes }
    }
}

impl DevicePort for DeviceWatch {
    fn vitals(&mut self) -> Vitals {
        *self.vitals.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn note(&mut self, doing: &str) {
        if let Some(notes) = &self.notes {
            notes.leave(doing);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_battery_counts_while_it_is_emptied() {
        let of = |batteries: &[(State, f32)]| power_of(batteries.iter().copied());
        assert_eq!(of(&[]), Power::Unknown);
        assert_eq!(of(&[(State::Discharging, f32::NAN)]), Power::Unknown);
        assert_eq!(of(&[(State::Charging, 0.2)]), Power::Mains);
        assert_eq!(of(&[(State::Paused, 0.8)]), Power::Mains);
        let two = [(State::Full, 1.0), (State::Discharging, 0.5)];
        assert_eq!(of(&two), Power::Battery { charge: 0.75 });
    }

    #[test]
    fn the_program_takes_some_memory() {
        let vitals = DeviceWatch::new(None).vitals();
        if cfg!(target_os = "linux") {
            assert!(vitals.memory_used_bytes.unwrap() > 1_000_000);
        }
    }
}
