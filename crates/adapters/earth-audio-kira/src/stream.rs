//! A sound that is made as it goes, for Kira to play.

use kira::info::Info;
use kira::sound::{Sound, SoundData};
use kira::{Frame, Panning};
use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How quickly loudness and side follow what they are set to, in seconds.
const FOLLOWS_S: f64 = 0.03;
/// How quickly what was playing dies away when nothing more has come, in
/// seconds, so that it does not click.
const DIES_S: f64 = 0.004;
/// The most sound kept waiting, in seconds. What is fed beyond that is not
/// kept.
const WAITING_MOST_S: usize = 5;

/// What both ends share.
struct Shared {
    /// Those of the left and the right by turns, if there are two channels.
    samples: VecDeque<f32>,
    gain: f32,
    side: f32,
    /// How long the sound takes to fade to its end, in seconds, once it has
    /// been told to end.
    ending_s: Option<f64>,
}

type Channel = Arc<Mutex<Shared>>;

fn lock(channel: &Channel) -> MutexGuard<'_, Shared> {
    // Held for the time it takes to copy a few hundred numbers.
    channel.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The end that is fed.
pub(crate) struct Tap {
    channel: Channel,
    /// How many samples go by in a second, in all its channels.
    rate_hz: u32,
}

impl Tap {
    pub(crate) fn feed(&self, samples: &[f32]) {
        let mut shared = lock(&self.channel);
        let room = (self.rate_hz as usize * WAITING_MOST_S).saturating_sub(shared.samples.len());
        shared.samples.extend(samples.iter().take(room).map(|one| {
            if one.is_finite() {
                one.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }));
    }

    pub(crate) fn waiting_seconds(&self) -> f64 {
        lock(&self.channel).samples.len() as f64 / f64::from(self.rate_hz)
    }

    pub(crate) fn set_level(&self, gain: f32, side: f32) {
        let mut shared = lock(&self.channel);
        shared.gain = gain;
        shared.side = side;
    }

    /// Fades the sound out over some seconds and ends it.
    pub(crate) fn end(&self, seconds: f64) {
        lock(&self.channel).ending_s = Some(seconds);
    }
}

/// The end Kira plays from, before and while it does.
pub(crate) struct LiveSound {
    channel: Channel,
    rate_hz: u32,
    /// Loudness and side as they are heard, following what is set.
    gain: f32,
    side: f32,
    /// What is left of the sound as it ends, 1 down to 0.
    left: f64,
    /// Whether it has two channels.
    is_wide: bool,
    /// The two samples being played between, and how far along.
    between: (Frame, Frame),
    along: f64,
}

impl LiveSound {
    pub(crate) fn new(rate_hz: u32, gain: f32, side: f32) -> Self {
        Self {
            channel: Arc::new(Mutex::new(Shared {
                samples: VecDeque::new(),
                gain,
                side,
                ending_s: None,
            })),
            rate_hz: rate_hz.max(1),
            gain,
            side,
            left: 1.0,
            is_wide: false,
            between: (Frame::ZERO, Frame::ZERO),
            along: 0.0,
        }
    }

    /// The same with two channels.
    pub(crate) fn wide(rate_hz: u32, gain: f32) -> Self {
        Self {
            is_wide: true,
            ..Self::new(rate_hz, gain, 0.0)
        }
    }
}

impl SoundData for LiveSound {
    type Error = Infallible;
    type Handle = Tap;

    fn into_sound(self) -> Result<(Box<dyn Sound>, Tap), Infallible> {
        let tap = Tap {
            channel: Arc::clone(&self.channel),
            rate_hz: self.rate_hz * if self.is_wide { 2 } else { 1 },
        };
        Ok((Box::new(self), tap))
    }
}

impl Sound for LiveSound {
    fn process(&mut self, out: &mut [Frame], dt: f64, _info: &Info) {
        let mut shared = lock(&self.channel);
        let follows = (dt / FOLLOWS_S).min(1.0) as f32;
        let dies = (-dt / DIES_S).exp() as f32;
        for frame in out {
            self.along += dt * f64::from(self.rate_hz);
            while self.along >= 1.0 {
                self.along -= 1.0;
                self.between.0 = self.between.1;
                let mut next = || shared.samples.pop_front();
                let fed = match next() {
                    Some(left) if self.is_wide => Some(Frame::new(left, next().unwrap_or(left))),
                    both => both.map(Frame::from_mono),
                };
                self.between.1 = fed.unwrap_or(self.between.1 * dies);
            }
            if let Some(seconds) = shared.ending_s {
                self.left = (self.left - dt / seconds.max(dt)).max(0.0);
            }
            self.gain += (shared.gain - self.gain) * follows;
            self.side += (shared.side - self.side) * follows;
            let (from, to) = self.between;
            let sample = from + (to - from) * self.along as f32;
            *frame = (sample * self.gain * self.left as f32).panned(Panning(self.side));
        }
    }

    fn finished(&self) -> bool {
        self.left <= 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira::info::MockInfoBuilder;

    /// Plays some seconds on a device of 48,000 samples a second.
    fn played(sound: &mut dyn Sound, seconds: f64) -> Vec<Frame> {
        let mut out = vec![Frame::ZERO; (seconds * 48_000.0) as usize];
        let info = MockInfoBuilder::new().build();
        for piece in out.chunks_mut(128) {
            sound.process(piece, 1.0 / 48_000.0, &info);
        }
        out
    }

    fn loudest(frames: &[Frame]) -> f32 {
        frames
            .iter()
            .map(|frame| frame.left.abs().max(frame.right.abs()))
            .fold(0.0, f32::max)
    }

    #[test]
    fn what_is_fed_is_played_at_its_own_rate_and_then_there_is_silence() {
        let (mut sound, tap) = LiveSound::new(24_000, 1.0, 0.0).into_sound().unwrap();
        assert_eq!(loudest(&played(sound.as_mut(), 0.05)), 0.0);
        let tone: Vec<f32> = (0..2_400)
            .map(|at| (at as f32 * 0.26).sin() * 0.5)
            .collect();
        tap.feed(&tone);
        assert!((tap.waiting_seconds() - 0.1).abs() < 1e-9);
        let first = played(sound.as_mut(), 0.05);
        assert!((tap.waiting_seconds() - 0.05).abs() < 0.001);
        assert!(
            (0.3..0.75).contains(&loudest(&first)),
            "{}",
            loudest(&first)
        );
        played(sound.as_mut(), 0.1);
        assert!(loudest(&played(sound.as_mut(), 0.05)) < 1e-3);
        // It goes on when more comes, and only ends when told to.
        assert!(!sound.finished());
        tap.feed(&tone);
        assert!(loudest(&played(sound.as_mut(), 0.05)) > 0.3);
        tap.end(0.02);
        played(sound.as_mut(), 0.03);
        assert!(sound.finished());
    }

    #[test]
    fn a_stream_on_one_side_is_louder_there_and_no_feeding_is_too_much() {
        let (mut sound, tap) = LiveSound::new(24_000, 1.0, 0.0).into_sound().unwrap();
        tap.set_level(0.5, 0.8);
        for _ in 0..100 {
            tap.feed(&[0.8; 24_000]);
        }
        assert!(tap.waiting_seconds() <= WAITING_MOST_S as f64);
        let out = played(sound.as_mut(), 0.5);
        let last = out[out.len() - 1];
        assert!(last.right > last.left * 1.5, "{last:?}");
        tap.feed(&[f32::NAN, 9.0]);
    }
}
