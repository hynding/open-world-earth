//! Shaking the gamepads.

use bevy::input::gamepad::{Gamepad, GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;
use ow_port_platform::Rumble;
use std::time::Duration;

use crate::host::SharedResource;

/// What Bevy is asked for, for one gamepad.
fn request(rumble: Rumble, gamepad: Entity) -> GamepadRumbleRequest {
    GamepadRumbleRequest::Add {
        duration: Duration::try_from_secs_f32(rumble.seconds).unwrap_or_default(),
        intensity: GamepadRumbleIntensity {
            strong_motor: rumble.strong,
            weak_motor: rumble.weak,
        },
        gamepad,
    }
}

/// Passes on what the core asked for in this frame to every gamepad. One without
/// motors does nothing with it, and so does a browser's, which the platform
/// adapter for browsers shakes.
pub(crate) fn shake_gamepads(
    shared: Res<SharedResource>,
    gamepads: Query<Entity, With<Gamepad>>,
    mut requests: MessageWriter<GamepadRumbleRequest>,
) {
    let rumbles = std::mem::take(&mut shared.0.lock().rumbles);
    for gamepad in &gamepads {
        requests.write_batch(rumbles.iter().map(|rumble| request(*rumble, gamepad)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rumble_reaches_the_motors_it_is_for() {
        let felt = Rumble {
            strong: 0.7,
            weak: 0.2,
            seconds: 0.25,
        };
        let GamepadRumbleRequest::Add {
            duration,
            intensity,
            gamepad,
        } = request(felt, Entity::PLACEHOLDER)
        else {
            panic!("a rumble is added");
        };
        assert_eq!(duration, Duration::from_millis(250));
        assert_eq!((intensity.strong_motor, intensity.weak_motor), (0.7, 0.2));
        assert_eq!(gamepad, Entity::PLACEHOLDER);
    }
}
