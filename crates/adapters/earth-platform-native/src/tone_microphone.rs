//! A microphone that hears a voice-like tone, for a computer with none.

use ow_port_voice::{MicrophonePort, MicrophoneState, VOICE_RATE_HZ};
use std::f64::consts::TAU;
use std::time::Instant;

/// The most that is heard at once, in seconds, by a reader that was away.
const HEARD_MOST_S: f64 = 1.0;
/// The pitch of the tone, in turns a second.
const PITCH_HZ: f64 = 160.0;
/// How many times a second the tone swells and fades, as syllables do.
const SYLLABLES_HZ: f64 = 3.0;

/// A stand-in for a microphone, in real time: a low tone that swells and
/// fades about as speech does. It lets voices be tried where nobody can
/// speak.
#[derive(Debug, Default)]
pub struct ToneMicrophone {
    /// When it was opened, and how many samples have been read since.
    open: Option<(Instant, u64)>,
}

impl ToneMicrophone {
    /// The microphone, closed.
    pub fn new() -> Self {
        Self::default()
    }
}

/// The sample at one moment, counted from when it was opened.
fn tone(at: u64) -> f32 {
    let t = at as f64 / f64::from(VOICE_RATE_HZ);
    let voice: f64 = (1..=8)
        .map(|harmonic| {
            let harmonic = f64::from(harmonic);
            (TAU * PITCH_HZ * harmonic * t).sin() / harmonic
        })
        .sum();
    let swell = 0.55 - 0.45 * (TAU * SYLLABLES_HZ * t).cos();
    (voice * swell * 0.2) as f32
}

impl MicrophonePort for ToneMicrophone {
    fn adapter_name(&self) -> String {
        "tone".to_owned()
    }

    fn open(&mut self) {
        if self.open.is_none() {
            self.open = Some((Instant::now(), 0));
        }
    }

    fn close(&mut self) {
        self.open = None;
    }

    fn state(&mut self) -> MicrophoneState {
        if self.open.is_some() {
            MicrophoneState::Open
        } else {
            MicrophoneState::Closed
        }
    }

    fn read(&mut self) -> Vec<f32> {
        let Some((since, read)) = &mut self.open else {
            return Vec::new();
        };
        let rate_hz = f64::from(VOICE_RATE_HZ);
        let due = (since.elapsed().as_secs_f64() * rate_hz) as u64;
        let from = (*read).max(due.saturating_sub((HEARD_MOST_S * rate_hz) as u64));
        *read = due;
        (from..due).map(tone).collect()
    }
    fn hears_loudspeakers(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_conformance::check_microphone;
    use std::time::Duration;

    #[test]
    fn the_tone_passes_the_microphone_checks() {
        check_microphone(&mut ToneMicrophone::new())
            .into_result()
            .unwrap();
    }

    #[test]
    fn it_is_heard_as_time_passes() {
        let mut microphone = ToneMicrophone::new();
        microphone.open();
        std::thread::sleep(Duration::from_millis(60));
        let heard = microphone.read();
        assert!(heard.len() >= 1_400, "{} samples", heard.len());
        assert!(heard.iter().all(|sample| sample.abs() < 0.6));
        assert!((0..24_000).map(tone).fold(0.0, f32::max) > 0.2);
    }
}
