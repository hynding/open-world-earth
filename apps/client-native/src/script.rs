//! Scripted key presses, so an automated capture can walk, drive and swim.

use ow_port_platform::{InputEvent, Key, PlatformCapabilities, PlatformPort, Viewport};

/// One scripted change of a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stroke {
    /// The frame it happens on, counted from the first drawn.
    pub(crate) frame: u32,
    /// The key.
    pub(crate) key: Key,
    /// Pressed, or released.
    pub(crate) pressed: bool,
}

fn key_named(name: &str) -> Option<Key> {
    const LETTERS: [Key; 26] = [
        Key::A,
        Key::B,
        Key::C,
        Key::D,
        Key::E,
        Key::F,
        Key::G,
        Key::H,
        Key::I,
        Key::J,
        Key::K,
        Key::L,
        Key::M,
        Key::N,
        Key::O,
        Key::P,
        Key::Q,
        Key::R,
        Key::S,
        Key::T,
        Key::U,
        Key::V,
        Key::W,
        Key::X,
        Key::Y,
        Key::Z,
    ];
    const DIGITS: [Key; 10] = [
        Key::Digit0,
        Key::Digit1,
        Key::Digit2,
        Key::Digit3,
        Key::Digit4,
        Key::Digit5,
        Key::Digit6,
        Key::Digit7,
        Key::Digit8,
        Key::Digit9,
    ];
    let name = name.to_ascii_lowercase();
    if let [only] = name.as_bytes() {
        return match only {
            b'a'..=b'z' => LETTERS.get(usize::from(only - b'a')).copied(),
            b'0'..=b'9' => DIGITS.get(usize::from(only - b'0')).copied(),
            b',' => Some(Key::Comma),
            b'.' => Some(Key::Period),
            _ => None,
        };
    }
    Some(match name.as_str() {
        "space" => Key::Space,
        "shift" => Key::ShiftLeft,
        "enter" => Key::Enter,
        "f9" => Key::F9,
        "escape" => Key::Escape,
        "backspace" => Key::Backspace,
        "left" => Key::ArrowLeft,
        "right" => Key::ArrowRight,
        "up" => Key::ArrowUp,
        "down" => Key::ArrowDown,
        _ => return None,
    })
}

/// Reads a script such as `60:+w 300:-w 320:e`: at each frame, `+` holds a
/// key down, `-` lets it go, and a bare key is pressed and let go on the
/// next frame.
pub(crate) fn parse_script(text: &str) -> Result<Vec<Stroke>, String> {
    let mut strokes = Vec::new();
    for word in text.split_whitespace() {
        let problem = || format!("{word:?} is not FRAME:+KEY, FRAME:-KEY or FRAME:KEY");
        let (frame, action) = word.split_once(':').ok_or_else(problem)?;
        let frame: u32 = frame.parse().map_err(|_| problem())?;
        let (name, presses): (&str, &[bool]) = match action.split_at_checked(1) {
            Some(("+", name)) => (name, &[true]),
            Some(("-", name)) => (name, &[false]),
            _ => (action, &[true, false]),
        };
        let key = key_named(name).ok_or_else(problem)?;
        for (later, pressed) in presses.iter().enumerate() {
            strokes.push(Stroke {
                frame: frame + later as u32,
                key,
                pressed: *pressed,
            });
        }
    }
    strokes.sort_by_key(|stroke| stroke.frame);
    Ok(strokes)
}

/// A platform that adds scripted key presses to whatever the real one
/// reports.
pub(crate) struct ScriptedPlatform {
    inner: Box<dyn PlatformPort>,
    script: Vec<Stroke>,
    frame: u32,
}

impl ScriptedPlatform {
    /// Wraps a platform; the script's frames count its input polls.
    pub(crate) fn new(inner: Box<dyn PlatformPort>, script: Vec<Stroke>) -> Self {
        Self {
            inner,
            script,
            frame: 0,
        }
    }
}

impl PlatformPort for ScriptedPlatform {
    fn capabilities(&self) -> PlatformCapabilities {
        self.inner.capabilities()
    }

    fn viewport(&self) -> Viewport {
        self.inner.viewport()
    }

    fn poll_input(&mut self) -> Vec<InputEvent> {
        self.frame += 1;
        let mut input = self.inner.poll_input();
        input.extend(
            self.script
                .iter()
                .filter(|stroke| stroke.frame == self.frame)
                .map(|stroke| InputEvent::Key {
                    key: stroke.key,
                    pressed: stroke.pressed,
                }),
        );
        input
    }

    fn set_pointer_captured(&mut self, captured: bool) {
        self.inner.set_pointer_captured(captured);
    }

    fn request_exit(&mut self) {
        self.inner.request_exit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_null::NullPlatform;

    #[test]
    fn a_script_holds_releases_and_taps_keys_on_their_frames() {
        let script = parse_script("3:+w 5:-w 2:e 3:+Shift").unwrap();
        let mut platform = ScriptedPlatform::new(Box::new(NullPlatform::new()), script);
        let key = |key, pressed| InputEvent::Key { key, pressed };
        assert_eq!(platform.poll_input(), vec![]);
        assert_eq!(platform.poll_input(), vec![key(Key::E, true)]);
        assert_eq!(
            platform.poll_input(),
            vec![
                key(Key::W, true),
                key(Key::E, false),
                key(Key::ShiftLeft, true)
            ]
        );
        assert_eq!(platform.poll_input(), vec![]);
        assert_eq!(platform.poll_input(), vec![key(Key::W, false)]);
    }

    #[test]
    fn a_script_that_makes_no_sense_is_refused() {
        for bad in ["w", "x:+w", "10:+hash", "10:+?", "10:", "10:++w"] {
            assert!(parse_script(bad).is_err(), "{bad}");
        }
        assert_eq!(parse_script("").unwrap(), vec![]);
    }

    #[test]
    fn every_letter_and_digit_and_the_keys_that_end_a_line_can_be_scripted() {
        let keys: Vec<Key> =
            parse_script("1:+q 2:+7 3:+0 4:+enter 5:+Escape 6:+backspace 7:+T 8:. 9:,")
                .unwrap()
                .into_iter()
                .map(|stroke| stroke.key)
                .collect();
        assert_eq!(
            keys,
            vec![
                Key::Q,
                Key::Digit7,
                Key::Digit0,
                Key::Enter,
                Key::Escape,
                Key::Backspace,
                Key::T,
                Key::Period,
                Key::Period,
                Key::Comma,
                Key::Comma
            ]
        );
    }
}
