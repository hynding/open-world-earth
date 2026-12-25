//! Saving what a session sounds like.

use earth_audio_kira::Recorder;
use ow_port_platform::{FrameControl, FrameHandler};
use ow_sound::wav_of;
use std::io::Write;

/// Moments of sound a second in a saved file.
pub(crate) const RATE_HZ: u32 = 48_000;

/// A session whose sound goes onto a tape frame by frame, and into a file
/// when it ends.
pub(crate) struct Taped {
    session: Box<dyn FrameHandler>,
    recorder: Recorder,
    path: String,
}

impl Taped {
    pub(crate) fn new(session: Box<dyn FrameHandler>, recorder: Recorder, path: String) -> Self {
        Self {
            session,
            recorder,
            path,
        }
    }
}

impl FrameHandler for Taped {
    fn frame(&mut self, elapsed_seconds: f64) -> FrameControl {
        let control = self.session.frame(elapsed_seconds);
        self.recorder.wind(elapsed_seconds);
        control
    }
}

impl Drop for Taped {
    fn drop(&mut self) {
        let samples = self.recorder.take();
        let seconds = samples.len() as f64 / 2.0 / f64::from(self.recorder.rate_hz());
        let wav = wav_of(&samples, self.recorder.rate_hz(), 2);
        // A closed output is no reason to fail on the way out.
        let _ = match std::fs::write(&self.path, wav) {
            Ok(()) => writeln!(
                std::io::stderr(),
                "sound: saved {seconds:.1} s of it to {}",
                self.path
            ),
            Err(error) => writeln!(
                std::io::stderr(),
                "the sound was not saved to {}: {error}",
                self.path
            ),
        };
    }
}
