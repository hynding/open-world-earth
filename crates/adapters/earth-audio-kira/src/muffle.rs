//! Takes the high part of a voice away, as walls and distance do.

use kira::Frame;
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

/// What is left of a voice below this is nothing, a hundred times quieter than
/// the quietest step of a sound card of 24 bits.
const NOTHING: f32 = 1.0e-9;

/// A low-pass filter of the second order, whose numbers are worked out once
/// for each short run of samples.
pub(crate) struct Muffle {
    wanted: ClearBelow,
    now_hz: f32,
    first: Frame,
    second: Frame,
}

fn is_nothing(frame: Frame) -> bool {
    frame.left.abs() < NOTHING && frame.right.abs() < NOTHING
}

impl Muffle {
    pub(crate) fn new(wanted: ClearBelow) -> Self {
        Self {
            now_hz: wanted.get(),
            wanted,
            first: Frame::ZERO,
            second: Frame::ZERO,
        }
    }

    /// Muffles a run of samples, which may be known to be silent, and says
    /// whether it still is.
    pub(crate) fn process(&mut self, run: &mut [Frame], dt: f64, is_silent: bool) -> bool {
        let wanted = self.wanted.get();
        if wanted != self.now_hz {
            let run_s = dt as f32 * run.len() as f32;
            let share = 1.0 - (-run_s / FOLLOWS_S).exp();
            self.now_hz *= (wanted / self.now_hz).powf(share);
        }
        let is_clear = self.now_hz > CLEAR_HZ * 0.98;
        if is_clear || (is_silent && is_nothing(self.first) && is_nothing(self.second)) {
            self.first = Frame::ZERO;
            self.second = Frame::ZERO;
            return is_silent;
        }
        // The filter as Andrew Simper writes it, which stays steady while it
        // is changed.
        let g = (PI * (self.now_hz * dt as f32).min(0.49)).tan();
        let k = 2.0 * FRAC_1_SQRT_2;
        let a = 1.0 / (1.0 + g * (g + k));
        for frame in run {
            let ahead = *frame - self.second;
            let middle = (self.first + ahead * g) * a;
            let low = self.second + middle * g;
            self.first = middle * 2.0 - self.first;
            self.second = low * 2.0 - self.second;
            *frame = low;
        }
        false
    }
}
