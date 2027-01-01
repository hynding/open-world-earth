//! Decoding a sound no further than it may go.
//!
//! A small file can hold hours, and what it says of its own length need not be
//! so. It is decoded a packet at a time, and given up once more has come out
//! than was allowed.

use crate::loaded::{Recorded, Samples};
use kira::Frame;
use ow_port_audio::AudioError;
use std::io::Cursor;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::formats::TrackType;
use symphonia::core::io::MediaSourceStream;

/// The rates a sound may be recorded at, in samples a second.
const RATES_HZ: std::ops::RangeInclusive<u32> = 1_000..=96_000;
/// The most channels one may have. Of more than two, the first two are heard.
const MOST_CHANNELS: usize = 8;

fn malformed(why: impl ToString) -> AudioError {
    AudioError::Malformed(why.to_string())
}

/// Decodes a sound that goes on for no longer than `most_s` seconds.
pub(crate) fn decode(bytes: &[u8], most_s: f64) -> Result<Recorded, AudioError> {
    let stream = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    let mut reader = symphonia::default::get_probe()
        .probe(
            &Default::default(),
            stream,
            Default::default(),
            Default::default(),
        )
        .map_err(malformed)?;
    let track = reader
        .default_track(TrackType::Audio)
        .ok_or_else(|| malformed("there is no sound in it"))?;
    let id = track.id;
    let Some(CodecParameters::Audio(how)) = &track.codec_params else {
        return Err(malformed("it does not say how its sound is written"));
    };
    let rate_hz = how
        .sample_rate
        .filter(|rate| RATES_HZ.contains(rate))
        .ok_or_else(|| malformed("it is recorded at no rate there is"))?;
    let most = (most_s.max(0.0) * f64::from(rate_hz)) as usize;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(how, &Default::default())
        .map_err(malformed)?;
    let mut frames: Vec<Frame> = Vec::new();
    let mut samples: Vec<f32> = Vec::new();
    while let Some(packet) = reader.next_packet().map_err(malformed)? {
        if packet.track_id != id {
            continue;
        }
        let decoded = decoder.decode(&packet).map_err(malformed)?;
        let channels = decoded.num_planes();
        if channels == 0 || channels > MOST_CHANNELS {
            return Err(malformed("it has no channels, or too many"));
        }
        if frames.len() + decoded.frames() > most {
            return Err(AudioError::TooLong);
        }
        decoded.copy_to_vec_interleaved(&mut samples);
        frames.extend(samples.chunks_exact(channels).map(|one| {
            // A number that is none would be heard for ever in the echo.
            let clean = |sample: &f32| {
                if sample.is_finite() {
                    sample.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            };
            match one {
                [left, right, ..] => Frame::new(clean(left), clean(right)),
                [middle] => Frame::from_mono(clean(middle)),
                [] => Frame::ZERO,
            }
        }));
    }
    if frames.is_empty() {
        return Err(malformed("there is nothing to hear in it"));
    }
    let is_one = frames.iter().all(|it| it.left == it.right);
    Ok(Recorded {
        rate_hz,
        samples: if is_one {
            Samples::Middle(frames.iter().map(|it| it.left).collect())
        } else {
            Samples::Sides(frames.into())
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_math::SeededRng;

    /// Half a second of a plain tone, in Ogg Vorbis.
    const TONE: &[u8] = include_bytes!("half-a-second.ogg");

    #[test]
    fn an_ogg_file_is_decoded_no_further_than_it_may_go() {
        let tone = decode(TONE, 1.0).unwrap();
        assert_eq!(tone.rate_hz, 16_000);
        assert!((7_900..=8_200).contains(&tone.samples.len()));
        let Samples::Middle(samples) = &tone.samples else {
            panic!("it is the same on both sides");
        };
        let loudest = (samples.iter()).fold(0.0, |most: f32, it| most.max(it.abs()));
        assert!(loudest > 0.05, "{loudest}");
        assert!(matches!(decode(TONE, 0.3), Err(AudioError::TooLong)));
        assert!(matches!(decode(TONE, f64::NAN), Err(AudioError::TooLong)));
    }

    #[test]
    fn spoiled_files_do_not_bring_it_down() {
        let mut rng = SeededRng::new(0x006f_6767);
        for _ in 0..2_000 {
            let mut bad = TONE.to_vec();
            for _ in 0..=rng.index(6) {
                let at = rng.index(bad.len());
                bad[at] = rng.next_u64() as u8;
            }
            if rng.chance(0.2) {
                bad.truncate(rng.index(bad.len()));
            }
            if let Ok(sound) = decode(&bad, 1.0) {
                assert!(match &sound.samples {
                    Samples::Middle(samples) => samples.iter().all(|it| it.is_finite()),
                    Samples::Sides(samples) =>
                        samples.iter().all(|it| (it.left + it.right).is_finite()),
                });
            }
        }
    }
}
