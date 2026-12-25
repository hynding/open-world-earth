//! Keeps everything together from being louder than a speaker can play.

use kira::Frame;
use kira::effect::{Effect, EffectBuilder};
use kira::info::Info;

/// The largest sample that is let through, where 1 is the most there is.
const MOST: f32 = 0.95;
/// How long it takes to let go again after something loud, in seconds.
const LETS_GO_S: f32 = 0.12;

/// Turns the whole mix down at once when it would be cut off, and back up
/// slowly, so that a crash is loud and not torn.
pub(crate) struct Limit {
    gain: f32,
}

impl Limit {
    pub(crate) fn new() -> Self {
        Self { gain: 1.0 }
    }
}

impl EffectBuilder for Limit {
    type Handle = ();

    fn build(self) -> (Box<dyn Effect>, ()) {
        (Box::new(self), ())
    }
}

impl Effect for Limit {
    fn process(&mut self, input: &mut [Frame], dt: f64, _info: &Info) {
        let lets_go = 1.0 - (-dt as f32 / LETS_GO_S).exp();
        for frame in input {
            self.gain += (1.0 - self.gain) * lets_go;
            let peak = frame.left.abs().max(frame.right.abs());
            if peak * self.gain > MOST {
                self.gain = MOST / peak;
            }
            *frame *= self.gain;
        }
    }
}
