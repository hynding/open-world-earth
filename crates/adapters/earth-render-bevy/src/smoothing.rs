//! How the edges of things are smoothed.
//!
//! Bevy looks at four places in each dot of the picture. A graphics card
//! hardly notices. A processor that draws in its place does: on Wilshire Boulevard
//! a frame in a browser took it 17.5 s with that, and 7 s without. There the
//! edges of the finished picture are smoothed instead, which costs one more
//! look at each dot.

use bevy::anti_alias::fxaa::Fxaa;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;

/// How the graphics interface names a device that is the processor itself.
const PROCESSOR: &str = "Cpu";

/// Has the finished picture smoothed where the processor draws it.
pub(crate) struct SmoothingPlugin;

impl Plugin for SmoothingPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(choose);
    }
}

/// Chooses how a new camera smooths edges.
fn choose(
    added: On<Add<Camera3d>>,
    device: Option<Res<RenderAdapterInfo>>,
    mut commands: Commands,
) {
    // Compared by name so that this crate need not name the graphics library
    // underneath Bevy.
    if device.is_some_and(|device| format!("{:?}", device.device_type) == PROCESSOR) {
        commands
            .entity(added.entity)
            .insert((Msaa::Off, Fxaa::default()));
    }
}
