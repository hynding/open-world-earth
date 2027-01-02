//! The echo port implemented with sonora, a port to Rust of the echo
//! canceller browsers use (WebRTC's AEC3).
//!
//! It is told what the loudspeakers were given and learns how that sounds
//! in the microphone, so it needs a second or so of sound before it works
//! well. No type of sonora's appears in this crate's interface.

use ow_port_voice::{EchoPort, VOICE_FRAME_SAMPLES, VOICE_RATE_HZ, VoiceError};
use sonora::config::EchoCanceller;
use sonora::{AudioProcessing, Config, StreamConfig};

/// How many samples the library takes at a time: 10 ms.
const STEP: usize = VOICE_RATE_HZ as usize / 100;

/// Takes the echo of the loudspeakers out of what the microphone hears.
pub struct SonoraEcho {
    /// Made when it is first needed: most who play never speak.
    processing: Option<Box<AudioProcessing>>,
}

impl SonoraEcho {
    /// An echo canceller that has heard nothing yet.
    pub fn new() -> Self {
        Self { processing: None }
    }

    fn processing(&mut self) -> &mut AudioProcessing {
        self.processing.get_or_insert_with(|| {
            let speech = StreamConfig::new(VOICE_RATE_HZ, 1);
            Box::new(
                AudioProcessing::builder()
                    .config(Config {
                        echo_canceller: Some(EchoCanceller::default()),
                        ..Config::default()
                    })
                    .capture_config(speech)
                    .render_config(speech)
                    .build(),
            )
        })
    }
}

impl Default for SonoraEcho {
    fn default() -> Self {
        Self::new()
    }
}

fn failed(error: impl std::fmt::Debug) -> VoiceError {
    VoiceError::Failed(format!("the echo canceller: {error:?}"))
}

impl EchoPort for SonoraEcho {
    fn adapter_name(&self) -> String {
        "sonora".to_owned()
    }

    fn clean(&mut self, played: &[f32], heard: &[f32]) -> Result<Vec<f32>, VoiceError> {
        for frame in [played, heard] {
            if frame.len() != VOICE_FRAME_SAMPLES {
                return Err(VoiceError::WrongLength(frame.len()));
            }
        }
        let processing = self.processing();
        let mut clean = vec![0.0; VOICE_FRAME_SAMPLES];
        // What the library would play instead. It changes nothing.
        let mut same = [0.0; STEP];
        for ((played, heard), clean) in played
            .chunks(STEP)
            .zip(heard.chunks(STEP))
            .zip(clean.chunks_mut(STEP))
        {
            processing
                .process_render_f32(&[played], &mut [&mut same])
                .map_err(failed)?;
            processing
                .process_capture_f32(&[heard], &mut [clean])
                .map_err(failed)?;
        }
        Ok(clean)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sonora_passes_the_echo_conformance_checks() {
        ow_conformance::check_echo(|| Box::new(SonoraEcho::new()), true)
            .into_result()
            .unwrap();
    }
}
