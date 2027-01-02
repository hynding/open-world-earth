//! Being asked to stop by the system: Control-C at a terminal, or the signal that a machine
//! sends the programs on it before it goes down.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What a program that was stopped by a signal ends with, as shells have it.
const STOPPED: i32 = 130;

/// Whether the system has asked the program to stop. A program that looks at it can finish
/// what it is at first.
#[derive(Debug, Clone, Default)]
pub struct StopAsked(Arc<AtomicBool>);

impl StopAsked {
    /// Listens from now on. Asked a second time, the program ends at once. Only one of these
    /// can be made in a program.
    pub fn listen() -> Result<Self, String> {
        let asked = Self::default();
        let told = asked.clone();
        ctrlc::set_handler(move || {
            if told.0.swap(true, Ordering::Relaxed) {
                std::process::exit(STOPPED);
            }
        })
        .map_err(|error| format!("the system does not tell when to stop: {error}"))?;
        Ok(asked)
    }

    /// Whether it has been asked to.
    pub fn is_asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Has the program do this last and end when the system asks it to stop. It takes the place of
/// a [`StopAsked`].
pub(crate) fn end_at_once_after(last: impl Fn() + Send + 'static) -> Result<(), String> {
    ctrlc::set_handler(move || {
        last();
        std::process::exit(STOPPED);
    })
    .map_err(|error| format!("the system does not tell when to stop: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_can_listen_once() {
        let asked = StopAsked::listen().unwrap();
        assert!(!asked.is_asked());
        assert!(StopAsked::listen().is_err());
    }
}
