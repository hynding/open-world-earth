//! Sets how loud a sound that was loaded is heard.
//!
//! Kira can do this too, but works the loudness out from decibels again for
//! every sample, which takes a browser longer than all else it does to a
//! sound. Here that is done once for each short run of samples, and what is
//! heard is the same.

use kira::command::{CommandReader, CommandWriter, ValueChangeCommand, command_writer_and_reader};
use kira::info::Info;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::sound::{Sound, SoundData};
use kira::{Decibels, Frame, Parameter, Tween, Value};

type SetLoudness = ValueChangeCommand<Decibels>;

/// A sound to be played, and how loud.
pub(crate) struct Loud {
    pub(crate) sound: StaticSoundData,
    pub(crate) loudness: Decibels,
}

/// What a playing sound is changed with.
pub(crate) struct LoudHandle {
    /// All but the loudness, which is always full here.
    pub(crate) rest: StaticSoundHandle,
    loudness: CommandWriter<SetLoudness>,
}

impl LoudHandle {
    pub(crate) fn set_loudness(&mut self, loudness: Decibels, tween: Tween) {
        self.loudness.write(ValueChangeCommand {
            target: Value::Fixed(loudness),
            tween,
        });
    }
}

struct LoudSound {
    sound: Box<dyn Sound>,
    loudness: Parameter<Decibels>,
    set: CommandReader<SetLoudness>,
}

impl SoundData for Loud {
    type Error = <StaticSoundData as SoundData>::Error;
    type Handle = LoudHandle;

    fn into_sound(self) -> Result<(Box<dyn Sound>, LoudHandle), Self::Error> {
        let (sound, rest) = self.sound.volume(Decibels::IDENTITY).into_sound()?;
        let (loudness, set) = command_writer_and_reader();
        let playing = LoudSound {
            sound,
            loudness: Parameter::new(Value::Fixed(self.loudness), self.loudness),
            set,
        };
        Ok((Box::new(playing), LoudHandle { rest, loudness }))
    }
}

impl Sound for LoudSound {
    fn on_start_processing(&mut self) {
        self.sound.on_start_processing();
        self.loudness.read_command(&mut self.set);
    }

    fn process(&mut self, out: &mut [Frame], dt: f64, info: &Info) {
        self.loudness.update(dt * out.len() as f64, info);
        self.sound.process(out, dt, info);
        let from = self.loudness.previous_value();
        let to = self.loudness.value();
        if from == to {
            let share = to.as_amplitude();
            for frame in out {
                *frame *= share;
            }
            return;
        }
        // Decibels that change evenly are a loudness that is multiplied by
        // the same number each time.
        let mut share = 10.0_f32.powf(from.0 / 20.0);
        let step = 10.0_f32.powf((to.0 - from.0) / (20.0 * out.len() as f32));
        for frame in out {
            share *= step;
            *frame *= share;
        }
    }

    fn finished(&self) -> bool {
        self.sound.finished()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira::info::MockInfoBuilder;
    use kira::sound::static_sound::StaticSoundSettings;
    use std::sync::Arc;
    use std::time::Duration;

    fn tone() -> StaticSoundData {
        let frames: Arc<[Frame]> = (0..24_000)
            .map(|at| Frame::from_mono((at as f32 * 0.11).sin()))
            .collect();
        StaticSoundData {
            sample_rate: 24_000,
            frames,
            settings: StaticSoundSettings::default(),
            slice: None,
        }
    }

    #[test]
    fn it_is_heard_as_loud_as_kira_would_play_it() {
        let begins = Decibels(-9.0);
        let (mut ours, mut handle) = Loud {
            sound: tone().panning(0.4),
            loudness: begins,
        }
        .into_sound()
        .unwrap();
        let (mut kiras, mut plain) = tone().panning(0.4).volume(begins).into_sound().unwrap();
        let info = MockInfoBuilder::new().build();
        let tween = Tween {
            duration: Duration::from_millis(30),
            ..Tween::default()
        };
        // Louder, much quieter, silent, and heard again, changed again before the last change is
        // over.
        for wanted in [-3.0, -40.0, -60.0, -60.0, -20.0, 2.0, 2.0, 0.0] {
            handle.set_loudness(Decibels(wanted), tween);
            plain.set_volume(Decibels(wanted), tween);
            ours.on_start_processing();
            kiras.on_start_processing();
            for length in [128, 128, 57, 128, 128, 128, 128] {
                let mut one = vec![Frame::ZERO; length];
                let mut other = one.clone();
                ours.process(&mut one, 1.0 / 48_000.0, &info);
                kiras.process(&mut other, 1.0 / 48_000.0, &info);
                for (one, other) in one.iter().zip(&other) {
                    let apart = (one.left - other.left)
                        .abs()
                        .max((one.right - other.right).abs());
                    // Kira's last sample before silence is silent, a thousandth lower.
                    assert!(apart <= 1.0e-3 * 1.42, "{one:?} {other:?}");
                    if other.left != 0.0 {
                        assert!(apart < 2.0e-5, "{one:?} {other:?}");
                    }
                }
            }
        }
    }
}
