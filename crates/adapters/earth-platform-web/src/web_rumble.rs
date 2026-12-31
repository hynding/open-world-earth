//! What a browser has to be asked for itself: its gamepads are shaken for a platform that
//! cannot, it is watched for letting go of the pointer, and it says how the device is tilted.

use crate::web_pointer::PointerWatch;
use crate::web_tilt::TiltWatch;
use ow_port_platform::{InputEvent, PlatformCapabilities, PlatformPort, Rumble, Viewport};

/// How much longer a gamepad is asked to go on than until the next change, in
/// milliseconds, so that it does not stop while the next frame is on its way.
const OVERLAP_MS: f64 = 60.0;

/// The rumbles going on. A browser's gamepad does one thing at a time, so they
/// are added up here.
#[derive(Debug, Default)]
struct Mix {
    /// Each with when it ends, in milliseconds.
    going: Vec<(Rumble, f64)>,
    /// Whether one has begun since the gamepads were last told.
    begun: bool,
}

impl Mix {
    fn add(&mut self, rumble: Rumble, now_ms: f64) {
        if let Some(felt) = rumble.felt() {
            self.going
                .push((felt, now_ms + f64::from(felt.seconds) * 1000.0));
            self.begun = true;
        }
    }

    /// What the gamepads are to do from now on, when that is something else than
    /// they do: nothing when the last rumble has ended, which they do by
    /// themselves.
    fn change(&mut self, now_ms: f64) -> Option<Rumble> {
        let before = self.going.len();
        self.going.retain(|(_, until_ms)| *until_ms > now_ms);
        let changed = std::mem::take(&mut self.begun) || self.going.len() != before;
        let next_ms = self
            .going
            .iter()
            .map(|(_, until_ms)| *until_ms)
            .min_by(f64::total_cmp)?;
        let sum = |motor: fn(&Rumble) -> f32| self.going.iter().map(|(one, _)| motor(one)).sum();
        changed
            .then_some(Rumble {
                strong: sum(|one| one.strong),
                weak: sum(|one| one.weak),
                seconds: ((next_ms - now_ms + OVERLAP_MS) / 1000.0) as f32,
            })?
            .felt()
    }
}

/// Any platform in a browser, with its rumbles sent to the gamepads through the
/// browser. Outside one they are felt by nobody.
pub struct WebRumble {
    inner: Box<dyn PlatformPort>,
    mix: Mix,
    pointer: PointerWatch,
    tilt: TiltWatch,
}

impl WebRumble {
    /// Adds rumbles to a platform.
    pub fn new(inner: Box<dyn PlatformPort>) -> Self {
        Self {
            inner,
            mix: Mix::default(),
            pointer: PointerWatch::default(),
            tilt: TiltWatch::default(),
        }
    }
}

impl PlatformPort for WebRumble {
    fn capabilities(&self) -> PlatformCapabilities {
        self.inner.capabilities()
    }

    fn viewport(&self) -> Viewport {
        self.inner.viewport()
    }

    fn poll_input(&mut self) -> Vec<InputEvent> {
        if let Some(rumble) = self.mix.change(crate::clock_ms()) {
            crate::shake(rumble);
        }
        let mut input = self.inner.poll_input();
        let is_held = crate::holds_pointer();
        input.extend(self.pointer.look(is_held, crate::clock_ms()));
        input.extend(self.tilt.look());
        input
    }

    fn set_pointer_captured(&mut self, captured: bool) {
        let has_gesture = crate::has_gesture();
        if self.pointer.ask(captured, has_gesture, crate::clock_ms()) {
            self.inner.set_pointer_captured(captured);
        }
    }

    fn watch_tilt(&mut self, watched: bool) {
        self.tilt.watch(watched);
    }

    fn rumble(&mut self, rumble: Rumble) {
        self.mix.add(rumble, crate::clock_ms());
    }

    fn copy_text(&mut self, text: &str) -> Result<(), String> {
        crate::copy_text(text)
    }

    fn request_exit(&mut self) {
        self.inner.request_exit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rumble(strong: f32, weak: f32, seconds: f32) -> Rumble {
        Rumble {
            strong,
            weak,
            seconds,
        }
    }

    #[test]
    fn rumbles_that_overlap_add_up_and_end_one_by_one() {
        let mut mix = Mix::default();
        assert_eq!(mix.change(0.0), None);
        mix.add(rumble(0.5, 0.0, 1.0), 0.0);
        let first = mix.change(0.0).unwrap();
        assert_eq!((first.strong, first.weak), (0.5, 0.0));
        assert!((first.seconds - 1.06).abs() < 1e-3);
        // Nothing new is asked for while nothing changes.
        assert_eq!(mix.change(100.0), None);
        mix.add(rumble(0.75, 0.25, 0.2), 500.0);
        let both = mix.change(500.0).unwrap();
        assert_eq!((both.strong, both.weak), (1.0, 0.25));
        assert!((both.seconds - 0.26).abs() < 1e-3);
        // The short one has ended and the long one goes on alone.
        let left = mix.change(710.0).unwrap();
        assert_eq!((left.strong, left.weak), (0.5, 0.0));
        assert_eq!(mix.change(1100.0), None);
    }

    #[test]
    fn a_platform_with_rumbles_passes_the_checks() {
        let mut platform = WebRumble::new(Box::new(ow_null::NullPlatform::default()));
        ow_conformance::check_platform(&mut platform)
            .into_result()
            .unwrap();
    }
}
