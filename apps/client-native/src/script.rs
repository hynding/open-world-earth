//! Scripted input, so an automated capture can walk, drive and swim, with
//! keys, a pointer, a gamepad or fingers.

use ow_port_platform::{
    GamepadAxis, GamepadButton, InputEvent, Key, PlatformCapabilities, PlatformPort, PointerButton,
    Rumble, TouchPhase, Viewport,
};
use std::time::Instant;

/// One scripted change of a key, a gamepad or a finger.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stroke {
    /// The frame it happens on, counted from the first drawn.
    pub(crate) frame: u32,
    /// What happens.
    pub(crate) event: InputEvent,
}

/// What can be pressed and let go.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Pressed {
    Key(Key),
    Button(GamepadButton),
    Pointer(PointerButton),
}

impl Pressed {
    fn event(self, pressed: bool) -> InputEvent {
        match self {
            Self::Key(key) => InputEvent::Key { key, pressed },
            Self::Button(button) => InputEvent::GamepadButton {
                gamepad: 0,
                button,
                pressed,
            },
            Self::Pointer(button) => InputEvent::PointerButton { button, pressed },
        }
    }
}

fn button_named(name: &str) -> Option<GamepadButton> {
    Some(match name {
        "south" => GamepadButton::South,
        "east" => GamepadButton::East,
        "west" => GamepadButton::West,
        "north" => GamepadButton::North,
        "lb" => GamepadButton::LeftShoulder,
        "rb" => GamepadButton::RightShoulder,
        "ls" => GamepadButton::LeftStick,
        "rs" => GamepadButton::RightStick,
        "up" => GamepadButton::DpadUp,
        "down" => GamepadButton::DpadDown,
        "left" => GamepadButton::DpadLeft,
        "right" => GamepadButton::DpadRight,
        "start" => GamepadButton::Start,
        "select" => GamepadButton::Select,
        _ => return None,
    })
}

/// Reads `pad.lx=0.5`: a stick or a trigger brought to a place.
fn axis_moved(text: &str) -> Option<InputEvent> {
    let (name, value) = text.strip_prefix("pad.")?.split_once('=')?;
    let axis = match name {
        "lx" => GamepadAxis::LeftStickX,
        "ly" => GamepadAxis::LeftStickY,
        "rx" => GamepadAxis::RightStickX,
        "ry" => GamepadAxis::RightStickY,
        "lt" => GamepadAxis::LeftTrigger,
        "rt" => GamepadAxis::RightTrigger,
        _ => return None,
    };
    let value: f32 = value.parse().ok()?;
    (-1.0..=1.0)
        .contains(&value)
        .then_some(InputEvent::GamepadAxis {
            gamepad: 0,
            axis,
            value,
        })
}

/// Reads `wheel.2=-1`: an axis of a steering wheel or a flight stick brought to a place. It is
/// a second device beside the gamepad, of a make of its own.
fn lever_moved(text: &str) -> Option<InputEvent> {
    let (axis, value) = text.strip_prefix("wheel.")?.split_once('=')?;
    let value: f32 = value.parse().ok()?;
    (-1.0..=1.0)
        .contains(&value)
        .then_some(InputEvent::DeviceAxis {
            gamepad: 1,
            make: 1,
            axis: axis.parse().ok()?,
            value,
        })
}

/// Reads `pad.make=7`: the gamepad says which make it is.
fn make_told(text: &str) -> Option<InputEvent> {
    let make = text.strip_prefix("pad.make=")?.parse().ok()?;
    Some(InputEvent::DeviceCame { gamepad: 0, make })
}

/// Reads `tilt=20,45`: a screen in the hands with its right side 20 degrees below its left,
/// lying back 45 degrees from upright, which it also does if only the first is said.
fn tilted(text: &str) -> Option<InputEvent> {
    let text = text.strip_prefix("tilt=")?;
    let (lean, back) = match text.split_once(',') {
        Some((lean, back)) => (lean, back.parse::<f32>().ok()?),
        None => (text, 45.0),
    };
    let (lean, back) = (lean.parse::<f32>().ok()?.to_radians(), back.to_radians());
    let up = [
        -lean.sin(),
        lean.cos() * back.cos(),
        lean.cos() * back.sin(),
    ];
    let is_known = up.iter().all(|part| part.is_finite());
    is_known.then_some(InputEvent::Tilted { up })
}

/// Reads `pointer@400,500`, which brings the pointer there, and `scroll=-3`, which turns
/// the wheel by so many lines.
fn pointed(text: &str) -> Option<InputEvent> {
    if let Some(at) = text.strip_prefix("pointer@") {
        let (x, y) = place(at)?;
        return Some(InputEvent::PointerAt { x, y });
    }
    let dy: f32 = text.strip_prefix("scroll=")?.parse().ok()?;
    dy.is_finite().then_some(InputEvent::Scroll { dx: 0.0, dy })
}

/// Reads `finger1@400,500`: a finger at a place in logical pixels.
fn finger(text: &str, phase: TouchPhase) -> Option<InputEvent> {
    let (id, at) = text.strip_prefix("finger")?.split_once('@')?;
    let (x, y) = place(at)?;
    Some(InputEvent::Touch {
        id: id.parse().ok()?,
        phase,
        x,
        y,
    })
}

/// Reads `400,500`: a place on the screen in logical pixels.
fn place(text: &str) -> Option<(f32, f32)> {
    let (x, y) = text.split_once(',')?;
    let px = |text: &str| text.parse::<f32>().ok().filter(|px| px.is_finite());
    Some((px(x)?, px(y)?))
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
        "f8" => Key::F8,
        "f9" => Key::F9,
        "escape" => Key::Escape,
        "backspace" => Key::Backspace,
        "left" => Key::ArrowLeft,
        "right" => Key::ArrowRight,
        "up" => Key::ArrowUp,
        "down" => Key::ArrowDown,
        "tab" => Key::Tab,
        "slash" => Key::Slash,
        "minus" => Key::Minus,
        "backquote" => Key::Backquote,
        "bracket-left" => Key::BracketLeft,
        "bracket-right" => Key::BracketRight,
        _ => return None,
    })
}

/// Reads a script such as `60:+w 300:-w 320:e`: at each frame, `+` holds a
/// key down, `-` lets it go, and a bare key is pressed and let go on the
/// next frame. `pad.south` and the like are buttons of a gamepad, and
/// `pad.ly=0.5` brings a stick or a trigger to a place, as `wheel.2=-1` does an axis of a
/// steering wheel or a flight stick. `+finger1@400,500`
/// puts a finger on the screen, a bare one moves it and `-` takes it off.
/// `tilt=20,45` tilts the screen to the right by 20 degrees as it lies back by 45, and
/// `pad.make=7` has the gamepad say its make.
/// `click@400,500` brings the pointer there and presses its button, `pointer@400,500` only
/// brings it there, `+button1` and `-button1` hold and let go its first button, `button2` is
/// the second, and `scroll=2` turns the wheel.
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
        let phase = match presses {
            [true] => TouchPhase::Started,
            [false] => TouchPhase::Ended,
            _ => TouchPhase::Moved,
        };
        let once = finger(name, phase)
            .or_else(|| make_told(action))
            .or_else(|| tilted(action))
            .or_else(|| axis_moved(action))
            .or_else(|| lever_moved(action))
            .or_else(|| pointed(action));
        if let Some(event) = once {
            strokes.push(Stroke { frame, event });
            continue;
        }
        let pressed = if let Some(button) = name.strip_prefix("pad.") {
            button_named(button).map(Pressed::Button)
        } else if let Some(at) = name.strip_prefix("click@") {
            let (x, y) = place(at).ok_or_else(problem)?;
            let event = InputEvent::PointerAt { x, y };
            strokes.push(Stroke { frame, event });
            Some(Pressed::Pointer(PointerButton::Primary))
        } else if name == "button1" {
            Some(Pressed::Pointer(PointerButton::Primary))
        } else if name == "button2" {
            Some(Pressed::Pointer(PointerButton::Secondary))
        } else {
            key_named(name).map(Pressed::Key)
        };
        let what = pressed.ok_or_else(problem)?;
        for (later, pressed) in presses.iter().enumerate() {
            strokes.push(Stroke {
                frame: frame + later as u32,
                event: what.event(*pressed),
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
    /// Whether the script tilts the screen.
    tilts: bool,
    /// What is still to come, the next last.
    left: Vec<Stroke>,
    frame: u32,
    /// Frames a second, when a script keeps the time.
    paced_hz: Option<f64>,
    /// When its first stroke fell, and on which frame.
    began: Option<(Instant, u32)>,
}

impl ScriptedPlatform {
    /// Wraps a platform; the script's frames count its input polls.
    pub(crate) fn new(inner: Box<dyn PlatformPort>, mut script: Vec<Stroke>) -> Self {
        script.reverse();
        Self {
            inner,
            tilts: script
                .iter()
                .any(|stroke| matches!(stroke.event, InputEvent::Tilted { .. })),
            left: script,
            frame: 0,
            paced_hz: None,
            began: None,
        }
    }

    /// Has the script keep the time from its first stroke on, at so many
    /// frames a second. A server does not wait for a client whose frame
    /// takes long, so a key held for a number of frames would otherwise be
    /// held for longer than the script says.
    pub(crate) fn keeping_time(mut self, frames_per_second: f64) -> Self {
        self.paced_hz = Some(frames_per_second);
        self
    }

    /// The frame the script is at.
    fn at(&self) -> u32 {
        match (self.paced_hz, self.began) {
            (Some(hz), Some((since, frame))) => {
                let passed = since.elapsed().as_secs_f64() * hz;
                self.frame.max(frame.saturating_add(passed as u32))
            }
            _ => self.frame,
        }
    }
}

impl PlatformPort for ScriptedPlatform {
    fn capabilities(&self) -> PlatformCapabilities {
        let inner = self.inner.capabilities();
        PlatformCapabilities {
            tilt: self.tilts || inner.tilt,
            ..inner
        }
    }

    fn viewport(&self) -> Viewport {
        self.inner.viewport()
    }

    fn poll_input(&mut self) -> Vec<InputEvent> {
        self.frame += 1;
        let mut input = self.inner.poll_input();
        let at = self.at();
        let mut pressed_now = Vec::new();
        while let Some(stroke) = self.left.last().copied() {
            // A tap is still seen as one when both its strokes are due.
            let held = match stroke.event {
                InputEvent::Key { key, pressed } => Some((Pressed::Key(key), pressed)),
                InputEvent::GamepadButton {
                    button, pressed, ..
                } => Some((Pressed::Button(button), pressed)),
                _ => None,
            };
            let ends_a_tap =
                held.is_some_and(|(what, pressed)| !pressed && pressed_now.contains(&what));
            if stroke.frame > at || ends_a_tap {
                break;
            }
            self.left.pop();
            self.began.get_or_insert_with(|| (Instant::now(), at));
            if let Some((what, true)) = held {
                pressed_now.push(what);
            }
            input.push(stroke.event);
        }
        input
    }

    fn set_pointer_captured(&mut self, captured: bool) {
        self.inner.set_pointer_captured(captured);
    }

    fn watch_tilt(&mut self, watched: bool) {
        self.inner.watch_tilt(watched);
    }

    fn rumble(&mut self, rumble: Rumble) {
        self.inner.rumble(rumble);
    }

    fn copy_text(&mut self, text: &str) -> Result<(), String> {
        self.inner.copy_text(text)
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
    fn a_click_goes_there_first() {
        let click = |pressed| InputEvent::PointerButton {
            button: PointerButton::Primary,
            pressed,
        };
        let strokes = parse_script("7:click@40,50").unwrap();
        let events: Vec<_> = strokes.iter().map(|s| (s.frame, s.event)).collect();
        let dragged = parse_script("1:pointer@4,5 1:+button2 2:pointer@9,5 3:-button2 4:scroll=-2");
        let dragged = dragged.unwrap();
        assert_eq!(dragged.len(), 5);
        assert_eq!(
            (dragged[1].event, dragged[4].event),
            (
                InputEvent::PointerButton {
                    button: PointerButton::Secondary,
                    pressed: true
                },
                InputEvent::Scroll { dx: 0.0, dy: -2.0 }
            )
        );
        let at = InputEvent::PointerAt { x: 40.0, y: 50.0 };
        assert_eq!(events, [(7, at), (7, click(true)), (8, click(false))]);
        assert!(parse_script("7:click@40").is_err());
    }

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
    fn a_script_that_keeps_the_time_catches_up_after_a_slow_frame() {
        let script = parse_script("1:+w 40:-w 41:e").unwrap();
        let mut platform =
            ScriptedPlatform::new(Box::new(NullPlatform::new()), script).keeping_time(1_000.0);
        let key = |key, pressed| InputEvent::Key { key, pressed };
        assert_eq!(platform.poll_input(), vec![key(Key::W, true)]);
        std::thread::sleep(std::time::Duration::from_millis(60));
        // The tap's two strokes fall on two frames all the same.
        assert_eq!(
            platform.poll_input(),
            vec![key(Key::W, false), key(Key::E, true)]
        );
        assert_eq!(platform.poll_input(), vec![key(Key::E, false)]);
        assert_eq!(platform.poll_input(), vec![]);
    }

    #[test]
    fn a_tilt_and_a_make_can_be_scripted() {
        let script = parse_script("1:pad.make=7 2:tilt=90 3:tilt=0,0").unwrap();
        let came = InputEvent::DeviceCame {
            gamepad: 0,
            make: 7,
        };
        assert_eq!(script[0].event, came);
        let ups: Vec<[f32; 3]> = (script.iter())
            .filter_map(|stroke| match stroke.event {
                InputEvent::Tilted { up } => Some(up),
                _ => None,
            })
            .collect();
        assert!((ups[0][0] + 1.0).abs() < 1e-5 && (ups[1][1] - 1.0).abs() < 1e-5);
        assert!(
            ScriptedPlatform::new(Box::new(NullPlatform::new()), script)
                .capabilities()
                .tilt
        );
    }

    #[test]
    fn a_gamepad_and_fingers_can_be_scripted() {
        let script = parse_script("1:pad.south 1:pad.ly=-0.5 2:+finger1@40,50.5").unwrap();
        let mut platform = ScriptedPlatform::new(Box::new(NullPlatform::new()), script);
        let south = |pressed| Pressed::Button(GamepadButton::South).event(pressed);
        assert_eq!(
            platform.poll_input(),
            vec![
                south(true),
                InputEvent::GamepadAxis {
                    gamepad: 0,
                    axis: GamepadAxis::LeftStickY,
                    value: -0.5
                }
            ]
        );
        assert_eq!(
            platform.poll_input(),
            vec![
                south(false),
                InputEvent::Touch {
                    id: 1,
                    phase: TouchPhase::Started,
                    x: 40.0,
                    y: 50.5
                }
            ]
        );
    }

    #[test]
    fn a_script_that_makes_no_sense_is_refused() {
        for bad in [
            "w",
            "x:+w",
            "10:+hash",
            "10:+?",
            "10:",
            "10:++w",
            "1:pad.lx=2",
            "1:pad.make=x",
            "1:tilt=a",
            "1:tilt=3,",
            "1:+pad.x",
            "1:finger@3",
            "1:+finger1@3,",
        ] {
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
                .filter_map(|stroke| match stroke.event {
                    InputEvent::Key { key, .. } => Some(key),
                    _ => None,
                })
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
