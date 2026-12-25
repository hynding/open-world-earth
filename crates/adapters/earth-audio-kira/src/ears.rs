//! Listens in on everything Kira plays.

use kira::Frame;
use kira::effect::{Effect, EffectBuilder};
use kira::info::Info;
use ow_port_audio::Played;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Default)]
struct Kept {
    keep: bool,
    played: Played,
}

/// What went through the mixer's last track, kept while it is asked for.
/// Clones share it.
#[derive(Clone, Default)]
pub(crate) struct Ears(Arc<Mutex<Kept>>);

impl Ears {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        // Held for the time it takes to copy a few hundred numbers.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn keep(&self, keep: bool) {
        let mut kept = self.kept();
        kept.keep = keep;
        kept.played.samples.clear();
        // So that nothing is allocated while sound is being made.
        let second = kept.played.rate_hz as usize;
        if keep {
            kept.played.samples.reserve(second);
        }
    }

    pub(crate) fn take(&self) -> Played {
        let mut kept = self.kept();
        let second = kept.played.rate_hz as usize;
        let rate_hz = kept.played.rate_hz;
        let room = if kept.keep { second } else { 0 };
        let samples = std::mem::replace(&mut kept.played.samples, Vec::with_capacity(room));
        Played { rate_hz, samples }
    }

    fn set_rate(&self, rate_hz: u32) {
        let mut kept = self.kept();
        kept.played.rate_hz = rate_hz;
        kept.played.samples.clear();
    }
}

impl EffectBuilder for Ears {
    type Handle = ();

    fn build(self) -> (Box<dyn Effect>, ()) {
        (Box::new(self), ())
    }
}

impl Effect for Ears {
    fn init(&mut self, sample_rate: u32, _internal_buffer_size: usize) {
        self.set_rate(sample_rate);
    }

    fn on_change_sample_rate(&mut self, sample_rate: u32) {
        self.set_rate(sample_rate);
    }

    fn process(&mut self, input: &mut [Frame], _dt: f64, _info: &Info) {
        let mut kept = self.kept();
        // A second that nobody has taken is enough.
        let room = (kept.played.rate_hz as usize).saturating_sub(kept.played.samples.len());
        if kept.keep {
            kept.played.samples.extend(
                input
                    .iter()
                    .take(room)
                    .map(|frame| (frame.left + frame.right) * 0.5),
            );
        }
    }
}
