//! The microphone port implemented with the browser's own.

use ow_port_voice::{MicrophonePort, MicrophoneState, Resampler, VOICE_RATE_HZ};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The most speech kept for a reader that does not come, in samples: two
/// seconds.
const KEPT_MOST: usize = 2 * VOICE_RATE_HZ as usize;

/// What the browser reports and the reader takes.
pub(crate) struct Hearing {
    state: MicrophoneState,
    resampler: Option<Resampler>,
    speech: Vec<f32>,
}

impl Hearing {
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn opened(&mut self, rate_hz: f64) {
        self.resampler = Resampler::from_rate(rate_hz as u32);
        self.state = if self.resampler.is_some() {
            MicrophoneState::Open
        } else {
            MicrophoneState::Failed(format!("it samples {rate_hz} times a second"))
        };
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn heard(&mut self, samples: &[f32]) {
        if let Some(resampler) = &mut self.resampler {
            self.speech.extend(resampler.take(samples));
        }
        let over = self.speech.len().saturating_sub(KEPT_MOST);
        self.speech.drain(..over);
    }

    pub(crate) fn failed(&mut self, why: String) {
        self.state = MicrophoneState::Failed(why);
    }
}

pub(crate) fn lock(hearing: &Mutex<Hearing>) -> MutexGuard<'_, Hearing> {
    hearing.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The microphone the browser lets the page use. The browser asks the
/// player when it is first opened, and gives it only to a page at an https
/// address or on the same computer. Outside a browser opening it fails.
#[derive(Default)]
pub struct WebMicrophone {
    hearing: Option<Arc<Mutex<Hearing>>>,
}

impl WebMicrophone {
    /// The microphone, closed. The player is asked nothing yet.
    pub fn new() -> Self {
        Self::default()
    }
}

impl MicrophonePort for WebMicrophone {
    fn adapter_name(&self) -> String {
        "browser microphone".to_owned()
    }

    fn open(&mut self) {
        if matches!(
            self.state(),
            MicrophoneState::Opening | MicrophoneState::Open
        ) {
            return;
        }
        let hearing = Arc::new(Mutex::new(Hearing {
            state: MicrophoneState::Opening,
            resampler: None,
            speech: Vec::new(),
        }));
        #[cfg(target_arch = "wasm32")]
        crate::browser::open_microphone(&hearing);
        #[cfg(not(target_arch = "wasm32"))]
        lock(&hearing).failed("this needs a browser".to_owned());
        self.hearing = Some(hearing);
    }

    fn close(&mut self) {
        if self.hearing.take().is_some() {
            #[cfg(target_arch = "wasm32")]
            crate::browser::close_microphone();
        }
    }

    fn state(&mut self) -> MicrophoneState {
        self.hearing
            .as_ref()
            .map_or(MicrophoneState::Closed, |hearing| {
                lock(hearing).state.clone()
            })
    }

    fn read(&mut self) -> Vec<f32> {
        self.hearing
            .as_ref()
            .map(|hearing| std::mem::take(&mut lock(hearing).speech))
            .unwrap_or_default()
    }
    fn hears_loudspeakers(&self) -> bool {
        // The browser takes the page's own sound out.
        false
    }
}

impl Drop for WebMicrophone {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_conformance::check_microphone;

    #[test]
    fn the_browser_microphone_passes_the_checks() {
        check_microphone(&mut WebMicrophone::new())
            .into_result()
            .unwrap();
    }

    #[test]
    fn what_the_browser_hears_is_read_as_speech() {
        let mut microphone = WebMicrophone::new();
        microphone.open();
        {
            let mut hearing = lock(microphone.hearing.as_ref().unwrap());
            hearing.opened(48_000.0);
            hearing.heard(&[0.25; 48_000]);
        }
        assert_eq!(microphone.state(), MicrophoneState::Open);
        let speech = microphone.read();
        assert!((23_900..=24_000).contains(&speech.len()));
        assert!(speech.iter().all(|sample| (sample - 0.25).abs() < 0.01));
        lock(microphone.hearing.as_ref().unwrap()).opened(0.0);
        assert!(matches!(microphone.state(), MicrophoneState::Failed(_)));
    }
}
