//! Translating Bevy's input events into the platform port's plain events.

use bevy::ecs::system::SystemParam;
use bevy::input::ButtonState;
use bevy::input::gamepad::{
    GamepadAxis as BevyAxis, GamepadButton as BevyButton, GamepadConnection,
    GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent,
};
use bevy::input::gestures::PinchGesture;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input::mouse::{MouseButton, MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel};
use bevy::input::touch::{TouchInput, TouchPhase as BevyPhase};
use bevy::prelude::*;
use bevy::window::{CursorMoved, WindowFocused};
use ow_port_platform::{GamepadAxis, GamepadButton, InputEvent, Key, PointerButton, TouchPhase};

use crate::host::SharedResource;

/// The number of pixels of scrolling counted as one line, for devices that
/// report pixels.
const SCROLL_PIXELS_PER_LINE: f32 = 40.0;

/// How far a button that says how far it is pressed goes down before it
/// counts, of 1.
const PRESSED_FROM: f32 = 0.5;

fn key(code: KeyCode) -> Option<Key> {
    Some(match code {
        KeyCode::KeyA => Key::A,
        KeyCode::KeyB => Key::B,
        KeyCode::KeyC => Key::C,
        KeyCode::KeyD => Key::D,
        KeyCode::KeyE => Key::E,
        KeyCode::KeyF => Key::F,
        KeyCode::KeyG => Key::G,
        KeyCode::KeyH => Key::H,
        KeyCode::KeyI => Key::I,
        KeyCode::KeyJ => Key::J,
        KeyCode::KeyK => Key::K,
        KeyCode::KeyL => Key::L,
        KeyCode::KeyM => Key::M,
        KeyCode::KeyN => Key::N,
        KeyCode::KeyO => Key::O,
        KeyCode::KeyP => Key::P,
        KeyCode::KeyQ => Key::Q,
        KeyCode::KeyR => Key::R,
        KeyCode::KeyS => Key::S,
        KeyCode::KeyT => Key::T,
        KeyCode::KeyU => Key::U,
        KeyCode::KeyV => Key::V,
        KeyCode::KeyW => Key::W,
        KeyCode::KeyX => Key::X,
        KeyCode::KeyY => Key::Y,
        KeyCode::KeyZ => Key::Z,
        KeyCode::Digit0 | KeyCode::Numpad0 => Key::Digit0,
        KeyCode::Digit1 | KeyCode::Numpad1 => Key::Digit1,
        KeyCode::Digit2 | KeyCode::Numpad2 => Key::Digit2,
        KeyCode::Digit3 | KeyCode::Numpad3 => Key::Digit3,
        KeyCode::Digit4 | KeyCode::Numpad4 => Key::Digit4,
        KeyCode::Digit5 | KeyCode::Numpad5 => Key::Digit5,
        KeyCode::Digit6 | KeyCode::Numpad6 => Key::Digit6,
        KeyCode::Digit7 | KeyCode::Numpad7 => Key::Digit7,
        KeyCode::Digit8 | KeyCode::Numpad8 => Key::Digit8,
        KeyCode::Digit9 | KeyCode::Numpad9 => Key::Digit9,
        KeyCode::F1 => Key::F1,
        KeyCode::F2 => Key::F2,
        KeyCode::F3 => Key::F3,
        KeyCode::F4 => Key::F4,
        KeyCode::F5 => Key::F5,
        KeyCode::F6 => Key::F6,
        KeyCode::F7 => Key::F7,
        KeyCode::F8 => Key::F8,
        KeyCode::F9 => Key::F9,
        KeyCode::F10 => Key::F10,
        KeyCode::F11 => Key::F11,
        KeyCode::F12 => Key::F12,
        KeyCode::ArrowUp => Key::ArrowUp,
        KeyCode::ArrowDown => Key::ArrowDown,
        KeyCode::ArrowLeft => Key::ArrowLeft,
        KeyCode::ArrowRight => Key::ArrowRight,
        KeyCode::Space => Key::Space,
        KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
        KeyCode::Escape => Key::Escape,
        KeyCode::Tab => Key::Tab,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::ShiftLeft => Key::ShiftLeft,
        KeyCode::ShiftRight => Key::ShiftRight,
        KeyCode::ControlLeft => Key::ControlLeft,
        KeyCode::ControlRight => Key::ControlRight,
        KeyCode::AltLeft => Key::AltLeft,
        KeyCode::AltRight => Key::AltRight,
        KeyCode::Minus => Key::Minus,
        KeyCode::Equal => Key::Equal,
        KeyCode::BracketLeft => Key::BracketLeft,
        KeyCode::BracketRight => Key::BracketRight,
        KeyCode::Comma => Key::Comma,
        KeyCode::Period => Key::Period,
        KeyCode::Slash => Key::Slash,
        KeyCode::Backquote => Key::Backquote,
        KeyCode::Semicolon => Key::Semicolon,
        KeyCode::Quote => Key::Quote,
        _ => return None,
    })
}

fn pointer_button(button: MouseButton) -> Option<PointerButton> {
    match button {
        MouseButton::Left => Some(PointerButton::Primary),
        MouseButton::Right => Some(PointerButton::Secondary),
        MouseButton::Middle => Some(PointerButton::Middle),
        _ => None,
    }
}

fn gamepad_button(button: BevyButton) -> Option<GamepadButton> {
    Some(match button {
        BevyButton::South => GamepadButton::South,
        BevyButton::East => GamepadButton::East,
        BevyButton::West => GamepadButton::West,
        BevyButton::North => GamepadButton::North,
        BevyButton::LeftTrigger => GamepadButton::LeftShoulder,
        BevyButton::RightTrigger => GamepadButton::RightShoulder,
        BevyButton::LeftTrigger2 => GamepadButton::LeftTrigger,
        BevyButton::RightTrigger2 => GamepadButton::RightTrigger,
        BevyButton::LeftThumb => GamepadButton::LeftStick,
        BevyButton::RightThumb => GamepadButton::RightStick,
        BevyButton::DPadUp => GamepadButton::DpadUp,
        BevyButton::DPadDown => GamepadButton::DpadDown,
        BevyButton::DPadLeft => GamepadButton::DpadLeft,
        BevyButton::DPadRight => GamepadButton::DpadRight,
        BevyButton::Start => GamepadButton::Start,
        BevyButton::Select => GamepadButton::Select,
        _ => return None,
    })
}

/// What a button or a trigger at `value`, 0 to 1, comes out as: a trigger
/// says how far it is pulled, and every button whether it is down.
fn from_button(gamepad: u8, button: BevyButton, value: f32) -> Vec<InputEvent> {
    let axis = match button {
        BevyButton::LeftTrigger2 => Some(GamepadAxis::LeftTrigger),
        BevyButton::RightTrigger2 => Some(GamepadAxis::RightTrigger),
        _ => None,
    };
    let axis = axis.map(|axis| InputEvent::GamepadAxis {
        gamepad,
        axis,
        value,
    });
    let button = gamepad_button(button).map(|button| InputEvent::GamepadButton {
        gamepad,
        button,
        pressed: value > PRESSED_FROM,
    });
    axis.into_iter().chain(button).collect()
}

fn gamepad_axis(axis: BevyAxis) -> Option<GamepadAxis> {
    Some(match axis {
        BevyAxis::LeftStickX => GamepadAxis::LeftStickX,
        BevyAxis::LeftStickY => GamepadAxis::LeftStickY,
        BevyAxis::RightStickX => GamepadAxis::RightStickX,
        BevyAxis::RightStickY => GamepadAxis::RightStickY,
        _ => return None,
    })
}

/// The number an axis goes by among those of its device. What gamepads have comes first, and
/// then what a device counts for itself.
fn axis_number(axis: BevyAxis) -> u32 {
    /// Set in the numbers a device counts for itself, which can be any.
    const ITS_OWN: u32 = 1 << 31;
    match axis {
        BevyAxis::LeftStickX => 0,
        BevyAxis::LeftStickY => 1,
        BevyAxis::LeftZ => 2,
        BevyAxis::RightStickX => 3,
        BevyAxis::RightStickY => 4,
        BevyAxis::RightZ => 5,
        BevyAxis::Other(code) => ITS_OWN | code,
    }
}

/// The same for a trigger, which some pedals pass for.
fn trigger_number(button: BevyButton) -> Option<u32> {
    match button {
        BevyButton::LeftTrigger2 => Some(6),
        BevyButton::RightTrigger2 => Some(7),
        _ => None,
    }
}

/// The number of a make and model: what its plug says, or else one made of its name.
fn make_of(name: &str, vendor: Option<u16>, product: Option<u16>) -> u32 {
    if let (Some(vendor), Some(product)) = (vendor, product) {
        return u32::from(vendor) << 16 | u32::from(product);
    }
    // Fowler, Noll and Vo's hash.
    name.bytes().fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

fn touch_phase(phase: BevyPhase) -> TouchPhase {
    match phase {
        BevyPhase::Started => TouchPhase::Started,
        BevyPhase::Moved => TouchPhase::Moved,
        BevyPhase::Ended | BevyPhase::Canceled => TouchPhase::Ended,
    }
}

/// What gamepads and touch screens did.
#[derive(SystemParam)]
pub(crate) struct Handhelds<'w, 's> {
    /// The gamepads that were plugged in or did something, in that order:
    /// a gamepad is called by its place here.
    known: Local<'s, Vec<Entity>>,
    /// The make of each that said what it is.
    makes: Local<'s, Vec<(Entity, u32)>>,
    connections: MessageReader<'w, 's, GamepadConnectionEvent>,
    buttons: MessageReader<'w, 's, RawGamepadButtonChangedEvent>,
    axes: MessageReader<'w, 's, RawGamepadAxisChangedEvent>,
    touches: MessageReader<'w, 's, TouchInput>,
}

/// The number a gamepad goes by, counted from 0.
fn number(known: &mut Vec<Entity>, gamepad: Entity) -> u8 {
    let place = known
        .iter()
        .position(|each| *each == gamepad)
        .unwrap_or_else(|| {
            known.push(gamepad);
            known.len() - 1
        });
    u8::try_from(place).unwrap_or(u8::MAX)
}

impl Handhelds<'_, '_> {
    fn collect(&mut self, events: &mut Vec<InputEvent>) {
        let connections: Vec<GamepadConnectionEvent> = self.connections.read().cloned().collect();
        for event in &connections {
            if let GamepadConnection::Connected {
                name,
                vendor_id,
                product_id,
            } = &event.connection
            {
                let make = make_of(name, *vendor_id, *product_id);
                self.makes.retain(|(known, _)| *known != event.gamepad);
                self.makes.push((event.gamepad, make));
                events.push(InputEvent::DeviceCame {
                    gamepad: number(&mut self.known, event.gamepad),
                    make,
                });
            }
        }
        let make = |makes: &[(Entity, u32)], gamepad: Entity| {
            let known = makes.iter().find(|(known, _)| *known == gamepad);
            known.map_or(0, |(_, make)| *make)
        };
        for event in self.buttons.read() {
            let gamepad = number(&mut self.known, event.gamepad);
            if let Some(axis) = trigger_number(event.button) {
                events.push(InputEvent::DeviceAxis {
                    gamepad,
                    make: make(&self.makes, event.gamepad),
                    axis,
                    value: event.value,
                });
            }
            events.extend(from_button(gamepad, event.button, event.value));
        }
        for event in self.axes.read() {
            let gamepad = number(&mut self.known, event.gamepad);
            events.push(InputEvent::DeviceAxis {
                gamepad,
                make: make(&self.makes, event.gamepad),
                axis: axis_number(event.axis),
                value: event.value,
            });
            if let Some(axis) = gamepad_axis(event.axis) {
                events.push(InputEvent::GamepadAxis {
                    gamepad,
                    axis,
                    value: event.value,
                });
            }
        }
        for event in connections {
            if event.connection != GamepadConnection::Disconnected {
                continue;
            }
            // One that is unplugged holds nothing down.
            let gamepad = number(&mut self.known, event.gamepad);
            events.push(InputEvent::DeviceGone { gamepad });
            for button in BevyButton::all() {
                events.extend(from_button(gamepad, button, 0.0));
            }
            for axis in BevyAxis::all().into_iter().filter_map(gamepad_axis) {
                events.push(InputEvent::GamepadAxis {
                    gamepad,
                    axis,
                    value: 0.0,
                });
            }
        }
        for event in self.touches.read() {
            events.push(InputEvent::Touch {
                id: event.id,
                phase: touch_phase(event.phase),
                x: event.position.x,
                y: event.position.y,
            });
        }
    }
}

/// Gathers this frame's input into the shared queue, before the core runs.
#[allow(clippy::too_many_arguments)]
pub(crate) fn collect_input(
    shared: Res<SharedResource>,
    mut keys: MessageReader<KeyboardInput>,
    mut motion: MessageReader<MouseMotion>,
    mut cursor: MessageReader<CursorMoved>,
    mut buttons: MessageReader<MouseButtonInput>,
    mut wheel: MessageReader<MouseWheel>,
    mut pinch: MessageReader<PinchGesture>,
    mut focus: MessageReader<WindowFocused>,
    mut handhelds: Handhelds<'_, '_>,
) {
    let mut events = Vec::new();
    for event in focus.read() {
        events.push(InputEvent::Focus {
            focused: event.focused,
        });
    }
    for event in keys.read() {
        if let Some(key) = key(event.key_code) {
            events.push(InputEvent::Key {
                key,
                pressed: event.state == ButtonState::Pressed,
            });
        }
    }
    // Bevy keeps no order between the kinds of input of a frame. A pointer goes to a place and
    // is pressed there, so where it went comes first: else a click that has the mouse look
    // around would turn the view by the whole way to the click.
    for event in motion.read() {
        events.push(InputEvent::PointerMoved {
            dx: event.delta.x,
            dy: event.delta.y,
        });
    }
    for event in cursor.read() {
        events.push(InputEvent::PointerAt {
            x: event.position.x,
            y: event.position.y,
        });
    }
    for event in buttons.read() {
        if let Some(button) = pointer_button(event.button) {
            events.push(InputEvent::PointerButton {
                button,
                pressed: event.state == ButtonState::Pressed,
            });
        }
    }
    for event in wheel.read() {
        let scale = if event.unit == MouseScrollUnit::Pixel {
            1.0 / SCROLL_PIXELS_PER_LINE
        } else {
            1.0
        };
        events.push(InputEvent::Scroll {
            dx: event.x * scale,
            dy: event.y * scale,
        });
    }
    for event in pinch.read() {
        events.push(InputEvent::Pinch {
            scale: 1.0 + event.0,
        });
    }
    handhelds.collect(&mut events);
    if !events.is_empty() {
        shared.0.lock().input.extend(events);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::SharedHandle;
    use ow_null::NullPlatform;
    use ow_port_platform::{PlatformPort, Viewport};

    #[test]
    fn a_trigger_says_how_far_and_whether_it_is_down() {
        let pulled = from_button(1, BevyButton::RightTrigger2, 0.75);
        assert_eq!(
            pulled,
            vec![
                InputEvent::GamepadAxis {
                    gamepad: 1,
                    axis: GamepadAxis::RightTrigger,
                    value: 0.75
                },
                InputEvent::GamepadButton {
                    gamepad: 1,
                    button: GamepadButton::RightTrigger,
                    pressed: true
                },
            ]
        );
        // The buttons over the triggers go by another name.
        let shoulder = from_button(0, BevyButton::LeftTrigger, 1.0);
        assert_eq!(
            shoulder,
            vec![InputEvent::GamepadButton {
                gamepad: 0,
                button: GamepadButton::LeftShoulder,
                pressed: true
            }]
        );
        assert!(from_button(0, BevyButton::Other(40), 1.0).is_empty());
    }

    #[test]
    fn a_make_is_known_by_its_plug_or_its_name() {
        assert_eq!(make_of("Wheel", Some(0x046d), Some(0xc24f)), 0x046d_c24f);
        assert_eq!(
            make_of("Wheel", None, None),
            make_of("Wheel", None, Some(1))
        );
        assert_ne!(make_of("Wheel", None, None), make_of("Stick", None, None));
    }

    /// An app that does no more than gather input.
    fn gathering() -> App {
        let mut app = App::new();
        let shared = SharedHandle::new(NullPlatform::new().capabilities(), Viewport::default());
        app.insert_resource(SharedResource(shared))
            .add_message::<KeyboardInput>()
            .add_message::<MouseMotion>()
            .add_message::<CursorMoved>()
            .add_message::<MouseButtonInput>()
            .add_message::<MouseWheel>()
            .add_message::<PinchGesture>()
            .add_message::<WindowFocused>()
            .add_message::<GamepadConnectionEvent>()
            .add_message::<RawGamepadButtonChangedEvent>()
            .add_message::<RawGamepadAxisChangedEvent>()
            .add_message::<TouchInput>()
            .add_systems(Update, collect_input);
        app
    }

    #[test]
    fn a_pointer_goes_to_a_place_before_it_is_pressed_there() {
        let mut app = gathering();
        let window = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(MouseMotion {
            delta: Vec2::new(480.0, 270.0),
        });
        app.world_mut().write_message(MouseButtonInput {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
            window,
        });
        app.update();
        let seen = std::mem::take(&mut app.world().resource::<SharedResource>().0.lock().input);
        assert_eq!(
            seen,
            vec![
                InputEvent::PointerMoved {
                    dx: 480.0,
                    dy: 270.0
                },
                InputEvent::PointerButton {
                    button: PointerButton::Primary,
                    pressed: true
                },
            ]
        );
    }

    #[test]
    fn a_window_passes_on_fingers_and_gamepads() {
        let mut app = gathering();
        let pad = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(TouchInput {
            phase: BevyPhase::Canceled,
            position: Vec2::new(12.0, 34.0),
            window: pad,
            force: None,
            id: 5,
        });
        app.world_mut()
            .write_message(RawGamepadAxisChangedEvent::new(
                pad,
                BevyAxis::LeftStickY,
                -0.5,
            ));
        // A pedal that no gamepad has.
        app.world_mut()
            .write_message(RawGamepadAxisChangedEvent::new(
                pad,
                BevyAxis::Other(9),
                1.0,
            ));
        app.world_mut().write_message(GamepadConnectionEvent::new(
            pad,
            GamepadConnection::Connected {
                name: "Wheel".to_owned(),
                vendor_id: Some(0x046d),
                product_id: Some(0xc24f),
            },
        ));
        app.update();
        let seen = std::mem::take(&mut app.world().resource::<SharedResource>().0.lock().input);
        assert_eq!(
            seen,
            vec![
                InputEvent::DeviceCame {
                    gamepad: 0,
                    make: 0x046d_c24f
                },
                InputEvent::DeviceAxis {
                    gamepad: 0,
                    make: 0x046d_c24f,
                    axis: 1,
                    value: -0.5
                },
                InputEvent::GamepadAxis {
                    gamepad: 0,
                    axis: GamepadAxis::LeftStickY,
                    value: -0.5
                },
                InputEvent::DeviceAxis {
                    gamepad: 0,
                    make: 0x046d_c24f,
                    axis: 0x8000_0009,
                    value: 1.0
                },
                InputEvent::Touch {
                    id: 5,
                    phase: TouchPhase::Ended,
                    x: 12.0,
                    y: 34.0
                },
            ]
        );
    }
}
