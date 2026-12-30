//! Noticing that a browser let go of the pointer it was holding.
//!
//! A page is not told the Escape key when that frees the pointer, and a page that asks for
//! the pointer may be refused. Both are seen by looking whether it is held.

use ow_port_platform::InputEvent;

/// How long a browser has to begin holding the pointer once asked, in milliseconds.
const ANSWERS_WITHIN_MS: f64 = 1_000.0;
/// And how many frames, for a page that is slow to draw is slow to ask as well.
const ANSWERS_WITHIN_LOOKS: u32 = 10;

/// What became of the last time the pointer was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum State {
    /// The game does not want it.
    #[default]
    Free,
    /// It was asked for at a time in milliseconds, and is not held yet after so many looks.
    Asked(f64, u32),
    /// It is held.
    Held,
}

/// Whether the browser holds the pointer as the game asked it to.
#[derive(Debug, Default)]
pub(crate) struct PointerWatch {
    state: State,
}

impl PointerWatch {
    /// The game asks for the pointer, or gives it back.
    pub(crate) fn ask(&mut self, captured: bool, now_ms: f64) {
        self.state = match (captured, self.state) {
            (false, _) => State::Free,
            (true, State::Free) => State::Asked(now_ms, 0),
            (true, going_on) => going_on,
        };
    }

    /// Looks again. `is_held` is whether the browser holds the pointer now. Says once that
    /// it was let go though the game still wants it.
    pub(crate) fn look(&mut self, is_held: bool, now_ms: f64) -> Option<InputEvent> {
        let by_player = match self.state {
            State::Free => return None,
            _ if is_held => {
                self.state = State::Held;
                return None;
            }
            State::Asked(asked_ms, looks)
                if now_ms - asked_ms < ANSWERS_WITHIN_MS || looks < ANSWERS_WITHIN_LOOKS =>
            {
                self.state = State::Asked(asked_ms, looks + 1);
                return None;
            }
            State::Asked(..) => false,
            State::Held => true,
        };
        self.state = State::Free;
        Some(InputEvent::PointerFreed { by_player })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREED: fn(bool) -> Option<InputEvent> =
        |by_player| Some(InputEvent::PointerFreed { by_player });

    #[test]
    fn a_player_who_frees_the_pointer_is_noticed_once() {
        let mut watch = PointerWatch::default();
        assert_eq!(watch.look(false, 0.0), None);
        watch.ask(true, 10.0);
        assert_eq!(watch.look(false, 20.0), None, "the browser takes a moment");
        assert_eq!(watch.look(true, 30.0), None);
        assert_eq!(watch.look(false, 40.0), FREED(true));
        assert_eq!(watch.look(false, 50.0), None);
    }

    #[test]
    fn a_pointer_given_back_is_not_lost_and_one_refused_is() {
        let mut watch = PointerWatch::default();
        watch.ask(true, 0.0);
        watch.look(true, 10.0);
        watch.ask(false, 20.0);
        assert_eq!(watch.look(false, 30.0), None);
        watch.ask(true, 40.0);
        for _ in 0..20 {
            assert_eq!(watch.look(false, 900.0), None);
        }
        assert_eq!(watch.look(false, 1_100.0), FREED(false));
        assert_eq!(watch.look(false, 9_000.0), None);
    }

    #[test]
    fn a_page_that_is_slow_to_draw_has_time_to_ask() {
        let mut watch = PointerWatch::default();
        watch.ask(true, 0.0);
        assert_eq!(watch.look(false, 2_000.0), None);
        assert_eq!(watch.look(false, 4_000.0), None);
        assert_eq!(watch.look(true, 6_000.0), None);
        assert_eq!(watch.look(false, 8_000.0), FREED(true));
    }
}
