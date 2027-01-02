//! Plays a sound that was loaded.
//!
//! Kira can do this too, but works the loudness, the side and the speed out
//! again for every sample, and as much for a sound that is too far away to
//! be heard. Kira runs on the one thread of a browser's page, where that took
//! longer than all else that is done to a sound. Here it is done once for
//! each short run of samples, and what is heard is the same.

use kira::command::{CommandReader, CommandWriter, ValueChangeCommand, command_writer_and_reader};
use kira::info::Info;
use kira::sound::{Sound, SoundData};
use kira::{Decibels, Frame, Panning, Parameter, PlaybackRate, Tween, Value};
use std::convert::Infallible;
use std::ops::{Add, Mul, Sub};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The samples of a sound. One that is the same on both sides is kept once.
#[derive(Clone)]
pub(crate) enum Samples {
    Middle(Arc<[f32]>),
    Sides(Arc<[Frame]>),
}

impl Samples {
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Middle(samples) => samples.len(),
            Self::Sides(samples) => samples.len(),
        }
    }
}

/// A sound that was loaded.
#[derive(Clone)]
pub(crate) struct Recorded {
    pub(crate) rate_hz: u32,
    pub(crate) samples: Samples,
}

/// A sound to be played, and how.
pub(crate) struct Loaded {
    pub(crate) sound: Recorded,
    pub(crate) looped: bool,
    pub(crate) loudness: Decibels,
    /// From -1 for the left to 1 for the right.
    pub(crate) side: f32,
    /// How fast, as a multiple of its recorded speed.
    pub(crate) rate: f64,
}

/// What a playing sound is changed with.
pub(crate) struct LoadedHandle {
    loudness: CommandWriter<ValueChangeCommand<Decibels>>,
    side: CommandWriter<ValueChangeCommand<Panning>>,
    rate: CommandWriter<ValueChangeCommand<PlaybackRate>>,
    stop: CommandWriter<Tween>,
    is_over: Arc<AtomicBool>,
}

impl LoadedHandle {
    pub(crate) fn set(&mut self, loudness: Decibels, side: f32, rate: f64, tween: Tween) {
        self.loudness.write(ValueChangeCommand {
            target: Value::Fixed(loudness),
            tween,
        });
        self.side.write(ValueChangeCommand {
            target: Value::Fixed(Panning(side)),
            tween,
        });
        self.rate.write(ValueChangeCommand {
            target: Value::Fixed(PlaybackRate(rate)),
            tween,
        });
    }

    /// Fades the sound out and ends it.
    pub(crate) fn stop(&mut self, tween: Tween) {
        self.stop.write(tween);
    }

    pub(crate) fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Relaxed)
    }
}

/// Where in its samples a sound is.
struct Place {
    /// The sample that is heard, and how far it is from there to the next.
    at: usize,
    along: f64,
    looped: bool,
    /// Whether it has come round, so that its end is what goes before its
    /// beginning.
    came_round: bool,
}

impl Place {
    /// Goes on by some samples, and says whether another one is heard now.
    fn go(&mut self, by: f64, length: usize) -> bool {
        self.along += by;
        if self.along < 1.0 {
            return false;
        }
        let whole = self.along as usize;
        self.along -= whole as f64;
        self.at = self.at.saturating_add(whole);
        if self.looped && self.at >= length {
            self.at %= length;
            self.came_round = true;
        }
        true
    }

    /// The sample before the one that is heard, that one, and the next two.
    fn around<S: Copy + Default>(&self, samples: &[S]) -> [S; 4] {
        if let Some(begins) = self.at.checked_sub(1)
            && let Some(&[a, b, c, d]) = samples.get(begins..begins.saturating_add(4))
        {
            return [a, b, c, d];
        }
        let before = match self.at.checked_sub(1) {
            Some(at) => samples.get(at),
            None => samples.last().filter(|_| self.came_round),
        };
        let from = |further: usize| {
            let at = self.at.saturating_add(further);
            let at = if self.looped { at % samples.len() } else { at };
            samples.get(at).copied().unwrap_or_default()
        };
        [
            before.copied().unwrap_or_default(),
            from(0),
            from(1),
            from(2),
        ]
    }
}

/// A number that changes evenly over a run of samples.
#[derive(Clone, Copy)]
struct Run<T> {
    from: T,
    to: T,
}

impl<T: Copy + PartialEq> Run<T> {
    fn steady(&self) -> Option<T> {
        (self.from == self.to).then_some(self.to)
    }
}

/// Decibels that change evenly are a loudness that is multiplied by the same
/// number each time: what it begins with, and that number.
fn louder(run: Run<Decibels>, length: f32) -> (f32, f32) {
    match run.steady() {
        Some(steady) => (steady.as_amplitude(), 1.0),
        None => (
            10.0_f32.powf(run.from.0 / 20.0),
            10.0_f32.powf((run.to.0 - run.from.0) / (20.0 * length)),
        ),
    }
}

/// How much of a sound goes to the left and to the right.
fn sides(side: f32) -> Frame {
    Frame::from_mono(1.0).panned(Panning(side))
}

/// How a run of samples is played.
struct Manner {
    share: f32,
    times: f32,
    side: Run<f32>,
    /// How many of its samples the sound goes on by.
    by: Run<f64>,
}

/// What is heard between the middle two of four samples, so far along from the one to the
/// other: on the curve that Kira draws, the third of Olli Niemitalo's
/// "Polynomial Interpolators for High-Quality Resampling of Oversampled Audio".
fn between<S>([before, here, next, after]: [S; 4], along: f32) -> Frame
where
    S: Copy + Add<Output = S> + Sub<Output = S> + Mul<f32, Output = S>,
    S: Into<Both>,
{
    let c1 = (next - before) * 0.5;
    let c2 = before - here * 2.5 + next * 2.0 - after * 0.5;
    let c3 = (after - before) * 0.5 + (here - next) * 1.5;
    let Both(heard) = (((c3 * along + c2) * along + c1) * along + here).into();
    heard
}

/// How many parts of a sample [`fill`] counts in.
const PARTS: f64 = 4_294_967_296.0;

/// In how many samples a sound may change sides evenly.
const FEW: usize = 8;

/// Fills `out` with a sound and goes on in it by as much.
fn fill<S>(out: &mut [Frame], samples: &[S], place: &mut Place, manner: &Manner)
where
    S: Copy + Default + Add<Output = S> + Sub<Output = S> + Mul<f32, Output = S>,
    S: Into<Both>,
{
    let each = 1.0 / out.len() as f64;
    let more = (manner.by.to - manner.by.from) * each;
    let mut by = manner.by.from;
    // Nearly always the whole run lies inside the sound. Then each sample can
    // be read where it is, with no look at where the sound begins and ends.
    let farthest = out.len() as f64 * manner.by.from.max(manner.by.to);
    let inside = place.at.checked_sub(1).and_then(|begins| {
        let ends = begins.saturating_add(farthest as usize).saturating_add(6);
        samples.get(begins..ends)
    });
    if let Some(inside) = inside {
        // Whole numbers of a small part of a sample are quicker to take apart
        // than fractions are.
        let mut at = (place.along * PARTS) as u64;
        let mut by = (by * PARTS) as i64;
        let more = (more * PARTS) as i64;
        for frame in &mut *out {
            let nth = (at >> 32) as usize;
            if let Some(&[a, b, c, d]) = inside.get(nth..nth.wrapping_add(4)) {
                let along = (at as u32) as f32 * (1.0 / PARTS as f32);
                *frame = between([a, b, c, d], along);
            }
            by = by.wrapping_add(more);
            at = at.wrapping_add_signed(by);
        }
        place.along = 0.0;
        place.go(at as f64 / PARTS, samples.len());
    } else {
        for frame in &mut *out {
            *frame = between(place.around(samples), place.along as f32);
            by += more;
            place.go(by, samples.len());
        }
    }
    // In a few samples it goes from one side to the other evenly.
    let more = (manner.side.to - manner.side.from) * each as f32;
    let mut louder = [1.0; FEW];
    let mut times = 1.0;
    for louder in &mut louder {
        times *= manner.times;
        *louder = times;
    }
    let steady = manner.side.steady().is_some();
    let (mut side, mut share) = (manner.side.from, manner.share);
    let mut now = sides(side);
    let (runs, rest) = out.as_chunks_mut::<FEW>();
    for run in runs {
        let mut step = Frame::ZERO;
        if !steady {
            side += more * FEW as f32;
            step = (sides(side) - now) / FEW as f32;
        }
        for nth in 0..FEW {
            let share = share * louder[nth];
            let passed = (nth + 1) as f32;
            run[nth].left *= (now.left + step.left * passed) * share;
            run[nth].right *= (now.right + step.right * passed) * share;
        }
        now += step * FEW as f32;
        share *= times;
    }
    for (frame, louder) in rest.iter_mut().zip(louder) {
        side += more;
        let sides = sides(side);
        frame.left *= sides.left * share * louder;
        frame.right *= sides.right * share * louder;
    }
}

/// What both sides hear of a sample.
struct Both(Frame);

impl From<f32> for Both {
    fn from(sample: f32) -> Self {
        Self(Frame::from_mono(sample))
    }
}

impl From<Frame> for Both {
    fn from(sample: Frame) -> Self {
        Self(sample)
    }
}

struct LoadedSound {
    sound: Recorded,
    place: Place,
    loudness: Parameter<Decibels>,
    side: Parameter<Panning>,
    rate: Parameter<PlaybackRate>,
    /// What is left of it once it was told to stop.
    left: Parameter<Decibels>,
    stopping: bool,
    set_loudness: CommandReader<ValueChangeCommand<Decibels>>,
    set_side: CommandReader<ValueChangeCommand<Panning>>,
    set_rate: CommandReader<ValueChangeCommand<PlaybackRate>>,
    stop: CommandReader<Tween>,
    is_over: Arc<AtomicBool>,
}

impl SoundData for Loaded {
    type Error = Infallible;
    type Handle = LoadedHandle;

    fn into_sound(self) -> Result<(Box<dyn Sound>, LoadedHandle), Infallible> {
        let (loudness, set_loudness) = command_writer_and_reader();
        let (side, set_side) = command_writer_and_reader();
        let (rate, set_rate) = command_writer_and_reader();
        let (stop, stops) = command_writer_and_reader();
        // With no samples there is nothing to come round to.
        let is_over = Arc::new(AtomicBool::new(self.sound.samples.len() == 0));
        let playing = LoadedSound {
            sound: self.sound,
            place: Place {
                at: 0,
                along: 0.0,
                looped: self.looped,
                came_round: false,
            },
            loudness: Parameter::new(Value::Fixed(self.loudness), self.loudness),
            side: Parameter::new(Value::Fixed(Panning(self.side)), Panning(self.side)),
            rate: Parameter::new(Value::Fixed(PlaybackRate(self.rate)), PlaybackRate(1.0)),
            left: Parameter::new(Value::Fixed(Decibels::IDENTITY), Decibels::IDENTITY),
            stopping: false,
            set_loudness,
            set_side,
            set_rate,
            stop: stops,
            is_over: Arc::clone(&is_over),
        };
        let handle = LoadedHandle {
            loudness,
            side,
            rate,
            stop,
            is_over,
        };
        Ok((Box::new(playing), handle))
    }
}

impl LoadedSound {
    fn end(&self) {
        self.is_over.store(true, Ordering::Relaxed);
    }
}

impl Sound for LoadedSound {
    fn on_start_processing(&mut self) {
        self.loudness.read_command(&mut self.set_loudness);
        self.side.read_command(&mut self.set_side);
        self.rate.read_command(&mut self.set_rate);
        if let Some(tween) = self.stop.read() {
            self.stopping = true;
            self.left.set(Value::Fixed(Decibels::SILENCE), tween);
        }
    }

    fn process(&mut self, out: &mut [Frame], dt: f64, info: &Info) {
        let lasts = dt * out.len() as f64;
        self.loudness.update(lasts, info);
        self.side.update(lasts, info);
        self.rate.update(lasts, info);
        if self.left.update(lasts, info) && self.stopping {
            self.end();
        }
        if self.finished() {
            out.fill(Frame::ZERO);
            return;
        }
        let length = out.len() as f32;
        let loudness = Run {
            from: self.loudness.previous_value(),
            to: self.loudness.value(),
        };
        let left = Run {
            from: self.left.previous_value(),
            to: self.left.value(),
        };
        let (share, times) = louder(loudness, length);
        let (share_left, times_left) = louder(left, length);
        let goes_by = |rate: PlaybackRate| f64::from(self.sound.rate_hz) * rate.0.abs() * dt;
        let manner = Manner {
            share: share * share_left,
            times: times * times_left,
            side: Run {
                from: self.side.previous_value().0,
                to: self.side.value().0,
            },
            by: Run {
                from: goes_by(self.rate.previous_value()),
                to: goes_by(self.rate.value()),
            },
        };
        let samples = self.sound.samples.len();
        if manner.share == 0.0 {
            // Nobody hears it, but it goes on.
            let Run { from, to } = manner.by;
            let whole = f64::from(length);
            self.place
                .go(whole * from + (to - from) * (whole + 1.0) * 0.5, samples);
            out.fill(Frame::ZERO);
        } else {
            match &self.sound.samples {
                Samples::Middle(samples) => fill(out, samples, &mut self.place, &manner),
                Samples::Sides(samples) => fill(out, samples, &mut self.place, &manner),
            }
        }
        if !self.place.looped && self.place.at > samples {
            self.end();
        }
    }

    fn finished(&self) -> bool {
        self.is_over.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira::info::MockInfoBuilder;
    use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle, StaticSoundSettings};
    use std::time::Duration;

    const DT: f64 = 1.0 / 48_000.0;

    /// A sound of two tones, one for each side, or of one for both.
    fn tones(length: usize, both: bool) -> Vec<Frame> {
        (0..length)
            .map(|at| {
                let left = (at as f32 * 0.11).sin();
                let right = if both {
                    left
                } else {
                    (at as f32 * 0.07).cos() * 0.8
                };
                Frame::new(left, right)
            })
            .collect()
    }

    /// The same sound, played by Kira and here.
    struct Pair {
        ours: Box<dyn Sound>,
        handle: LoadedHandle,
        kiras: Box<dyn Sound>,
        plain: StaticSoundHandle,
    }

    impl Pair {
        fn new(frames: Vec<Frame>, one_side: bool, looped: bool) -> Self {
            let (loudness, side, rate) = (Decibels(-9.0), 0.4, 0.93);
            let samples = if one_side {
                Samples::Middle(frames.iter().map(|it| it.left).collect())
            } else {
                Samples::Sides(frames.clone().into())
            };
            let (ours, handle) = Loaded {
                sound: Recorded {
                    rate_hz: 24_000,
                    samples,
                },
                looped,
                loudness,
                side,
                rate,
            }
            .into_sound()
            .unwrap();
            let mut data = StaticSoundData {
                sample_rate: 24_000,
                frames: frames.into(),
                settings: StaticSoundSettings::default(),
                slice: None,
            }
            .panning(side)
            .volume(loudness)
            .playback_rate(rate);
            if looped {
                data = data.loop_region(..);
            }
            let (kiras, plain) = data.into_sound().unwrap();
            Self {
                ours,
                handle,
                kiras,
                plain,
            }
        }

        fn set(&mut self, loudness: f32, side: f32, rate: f64) {
            let tween = lasting(30);
            self.handle.set(Decibels(loudness), side, rate, tween);
            self.plain.set_volume(Decibels(loudness), tween);
            self.plain.set_panning(side, tween);
            self.plain.set_playback_rate(rate, tween);
        }

        /// Plays both for a while and says how loud it was at most.
        fn play(&mut self) -> f32 {
            let info = MockInfoBuilder::new().build();
            self.ours.on_start_processing();
            self.kiras.on_start_processing();
            let mut loudest = 0.0_f32;
            for length in [128, 128, 57, 128, 128, 128, 128] {
                let mut one = vec![Frame::ZERO; length];
                let mut other = one.clone();
                self.ours.process(&mut one, DT, &info);
                self.kiras.process(&mut other, DT, &info);
                assert_eq!(self.ours.finished(), self.kiras.finished());
                for (one, other) in one.iter().zip(&other) {
                    let apart = (one.left - other.left)
                        .abs()
                        .max((one.right - other.right).abs());
                    // Kira's last sample before silence is silent, a thousandth lower.
                    assert!(apart <= 1.0e-3 * 1.42, "{one:?} {other:?}");
                    if other.left != 0.0 {
                        assert!(apart < 1.0e-4, "{one:?} {other:?}");
                    }
                    loudest = loudest.max(other.left.abs());
                }
            }
            loudest
        }
    }

    fn lasting(ms: u64) -> Tween {
        Tween {
            duration: Duration::from_millis(ms),
            ..Tween::default()
        }
    }

    #[test]
    fn it_is_heard_as_kira_would_play_it() {
        for (one_side, looped) in [(true, true), (false, true), (true, false), (false, false)] {
            let mut pair = Pair::new(tones(2_500, one_side), one_side, looped);
            // Louder, much quieter, silent, and heard again, changed again before the last
            // change is over, from side to side and faster and slower.
            let wanted = [
                (-3.0, 0.4, 0.93),
                (-40.0, -0.8, 1.0),
                (-60.0, -0.8, 1.3),
                (-60.0, 0.0, 1.3),
                (-20.0, 0.0, 2.6),
                (2.0, 0.8, 0.4),
                (2.0, 0.8, 0.4),
                (0.0, 0.0, 1.0),
            ];
            for (loudness, side, rate) in wanted {
                pair.set(loudness, side, rate);
                pair.play();
            }
            assert_ne!(looped, pair.handle.is_over());
        }
    }

    #[test]
    fn a_short_loop_comes_round_as_kiras_does() {
        for length in [1, 2, 3, 5, 40] {
            let mut pair = Pair::new(tones(length, false), false, true);
            for _ in 0..3 {
                pair.play();
            }
        }
    }

    #[test]
    fn it_fades_out_and_ends_when_told_to_stop() {
        let mut pair = Pair::new(tones(24_000, true), true, true);
        assert!(pair.play() > 0.1);
        pair.handle.stop(lasting(25));
        pair.plain.stop(lasting(25));
        assert!(pair.play() > 0.0);
        assert!(!pair.handle.is_over());
        pair.play();
        assert!(pair.handle.is_over());
        assert_eq!(pair.play(), 0.0);
    }

    #[test]
    fn a_sound_of_nothing_is_over_at_once() {
        for looped in [true, false] {
            let (mut sound, handle) = Loaded {
                sound: Recorded {
                    rate_hz: 24_000,
                    samples: Samples::Middle(Arc::new([])),
                },
                looped,
                loudness: Decibels::IDENTITY,
                side: 0.0,
                rate: 1.0,
            }
            .into_sound()
            .unwrap();
            assert!(handle.is_over());
            let mut out = [Frame::from_mono(1.0); 8];
            sound.process(&mut out, DT, &MockInfoBuilder::new().build());
            assert_eq!(out, [Frame::ZERO; 8]);
        }
    }
}
