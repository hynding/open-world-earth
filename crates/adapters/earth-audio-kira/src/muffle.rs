//! Takes the high part of a voice away, as walls and distance do.

use kira::Frame;
use kira::effect::{Effect, EffectBuilder};
use kira::info::Info;
use std::f32::consts::{FRAC_1_SQRT_2, PI};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// A voice that is clear up to here, in hertz, is not touched: nothing is
/// left to hear above it.
const CLEAR_HZ: f32 = 15_000.0;
/// The lowest pitch a voice can be left clear up to, in hertz.
const DULLEST_HZ: f32 = 40.0;
/// How quickly it follows what it is set to, in seconds.
const FOLLOWS_S: f32 = 0.05;

/// The pitch a voice is clear up to, set from outside while it plays.
#[derive(Clone)]
pub(crate) struct ClearBelow(Arc<AtomicU32>);

fn within(hz: f32) -> f32 {
    // Not a number means nothing was said, so nothing is taken away.
    if hz.is_nan() {
        CLEAR_HZ
    } else {
        hz.clamp(DULLEST_HZ, CLEAR_HZ)
    }
}

impl ClearBelow {
    pub(crate) fn new(hz: f32) -> Self {
        Self(Arc::new(AtomicU32::new(within(hz).to_bits())))
    }

    pub(crate) fn set(&self, hz: f32) {
        self.0.store(within(hz).to_bits(), Ordering::Relaxed);
    }

    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// The effect: a low-pass filter of the second order, whose numbers are
/// worked out once for each short run of samples.
struct Muffle {
    wanted: ClearBelow,
    now_hz: f32,
    first: Frame,
    second: Frame,
}

impl EffectBuilder for ClearBelow {
    type Handle = ();

    fn build(self) -> (Box<dyn Effect>, ()) {
        let now_hz = self.get();
        let muffle = Muffle {
            wanted: self,
            now_hz,
            first: Frame::ZERO,
            second: Frame::ZERO,
        };
        (Box::new(muffle), ())
    }
}

impl Effect for Muffle {
    fn process(&mut self, input: &mut [Frame], dt: f64, _info: &Info) {
        let wanted = self.wanted.get();
        let run_s = dt as f32 * input.len() as f32;
        let share = 1.0 - (-run_s / FOLLOWS_S).exp();
        self.now_hz *= (wanted / self.now_hz).powf(share);
        if self.now_hz > CLEAR_HZ * 0.98 {
            self.first = Frame::ZERO;
            self.second = Frame::ZERO;
            return;
        }
        // The filter as Andrew Simper writes it, which stays steady while it
        // is changed.
        let g = (PI * (self.now_hz * dt as f32).min(0.49)).tan();
        let k = 2.0 * FRAC_1_SQRT_2;
        let a = 1.0 / (1.0 + g * (g + k));
        for frame in input {
            let ahead = *frame - self.second;
            let middle = (self.first + ahead * g) * a;
            let low = self.second + middle * g;
            self.first = middle * 2.0 - self.first;
            self.second = low * 2.0 - self.second;
            *frame = low;
        }
    }
}
