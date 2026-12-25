//! The voice codec port implemented with Opus.
//!
//! [`OpusVoice`] packs speech with ropus, an Opus codec written in Rust, so
//! it is the same codec in a desktop program and in a browser page, and a
//! player in one hears a player in the other. A second of speech takes about
//! 3 kB. No ropus type appears in this crate's interface.

use ow_port_voice::{
    MAX_PACKED_BYTES, VOICE_FRAME_SAMPLES, VOICE_RATE_HZ, VoiceCodecPort, VoiceDecoder,
    VoiceEncoder, VoiceError, VoiceFormat,
};
use ropus::{Application, Bitrate, Channels, DecodeMode, Decoder, Encoder, Signal};

/// What a second of speech may take, in bits.
const BITS_PER_SECOND: u32 = 24_000;
/// How hard the encoder looks for a smaller packet, 0 to 10. Five takes
/// well under a millisecond a frame and sounds near enough to ten.
const COMPLEXITY: u8 = 5;
/// The share of frames the encoder expects to be lost, in percent. The more
/// it expects, the less each frame leans on the one before.
const LOSS_PERCENT: u8 = 5;

/// Speech packed as Opus.
#[derive(Debug, Clone, Copy, Default)]
pub struct OpusVoice;

struct Packer(Encoder);

impl VoiceEncoder for Packer {
    fn encode(&mut self, frame: &[f32]) -> Result<Vec<u8>, VoiceError> {
        if frame.len() != VOICE_FRAME_SAMPLES {
            return Err(VoiceError::WrongLength(frame.len()));
        }
        let mut packed = [0; MAX_PACKED_BYTES];
        let length = self
            .0
            .encode_float(frame, &mut packed)
            .map_err(|error| VoiceError::Failed(error.to_string()))?;
        Ok(packed.get(..length).unwrap_or_default().to_vec())
    }
}

struct Unpacker(Decoder);

impl VoiceDecoder for Unpacker {
    fn decode(&mut self, packed: Option<&[u8]>) -> Result<Vec<f32>, VoiceError> {
        if packed.is_some_and(<[u8]>::is_empty) {
            return Err(VoiceError::Malformed("it is empty".to_owned()));
        }
        let mut frame = vec![0.0; VOICE_FRAME_SAMPLES];
        // To Opus a packet with nothing in it is one that was lost.
        let length = self
            .0
            .decode_float(packed.unwrap_or_default(), &mut frame, DecodeMode::Normal)
            .map_err(|error| VoiceError::Malformed(error.to_string()))?;
        if length != VOICE_FRAME_SAMPLES {
            return Err(VoiceError::Malformed(format!("it holds {length} samples")));
        }
        Ok(frame)
    }
}

impl VoiceCodecPort for OpusVoice {
    fn adapter_name(&self) -> String {
        "opus".to_owned()
    }

    fn format(&self) -> VoiceFormat {
        VoiceFormat::OPUS
    }

    fn encoder(&self) -> Result<Box<dyn VoiceEncoder>, VoiceError> {
        let bits = Bitrate::try_bits(BITS_PER_SECOND)
            .map_err(|error| VoiceError::Failed(format!("{error:?}")))?;
        let encoder = Encoder::builder(VOICE_RATE_HZ, Channels::Mono, Application::Voip)
            .bitrate(bits)
            .complexity(COMPLEXITY)
            .signal(Signal::Voice)
            .packet_loss_perc(LOSS_PERCENT)
            .build()
            .map_err(|error| VoiceError::Failed(error.to_string()))?;
        Ok(Box::new(Packer(encoder)))
    }

    fn decoder(&self) -> Result<Box<dyn VoiceDecoder>, VoiceError> {
        Decoder::new(VOICE_RATE_HZ, Channels::Mono)
            .map(|decoder| Box::new(Unpacker(decoder)) as Box<dyn VoiceDecoder>)
            .map_err(|error| VoiceError::Failed(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_conformance::check_voice_codec;

    #[test]
    fn opus_passes_the_voice_codec_checks() {
        check_voice_codec(&OpusVoice).into_result().unwrap();
    }

    #[test]
    fn a_second_of_speech_takes_about_three_kilobytes() {
        let mut encoder = OpusVoice.encoder().unwrap();
        let bytes: usize = (0..50)
            .map(|index| {
                let frame: Vec<f32> = (0..VOICE_FRAME_SAMPLES)
                    .map(|at| {
                        let t = (index * VOICE_FRAME_SAMPLES + at) as f32 / VOICE_RATE_HZ as f32;
                        (t * 900.0).sin() * 0.2 + (t * 5_700.0).sin() * 0.1
                    })
                    .collect();
                encoder.encode(&frame).unwrap().len()
            })
            .sum();
        assert!((1_000..4_000).contains(&bytes), "{bytes} bytes");
    }

    /// Any stranger can send any bytes, so none may bring the program down.
    #[test]
    fn no_packet_breaks_the_decoder() {
        let mut decoder = OpusVoice.decoder().unwrap();
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut random = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..20_000 {
            let length = 1 + (random() % 90) as usize;
            let mut packet: Vec<u8> = (0..length).map(|_| random() as u8).collect();
            // Half of them begin as this codec's own do.
            if random() % 2 == 0 {
                packet[0] = [0x48, 0x58, 0x68, 0x78, 0xB8, 0xD8][(random() % 6) as usize];
            }
            if let Ok(frame) = decoder.decode(Some(&packet)) {
                assert!(frame.iter().all(|sample| sample.is_finite()));
            }
            if random() % 8 == 0 {
                let _ = decoder.decode(None);
            }
        }
    }
}
