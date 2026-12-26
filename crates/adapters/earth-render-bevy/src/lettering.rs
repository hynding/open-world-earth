//! The letters text is drawn with.

use bevy::asset::{AssetId, Assets};
use bevy::prelude::{App, Plugin};
use bevy::text::Font;

/// Fira Mono, by Mozilla and Telefonica, under the SIL Open Font License 1.1, which is
/// beside it. The engine's own is the same face with the letters of English alone.
const FONT: &[u8] = include_bytes!("../assets/FiraMono-Medium.ttf");

/// Has all text that names no font drawn with [`FONT`].
pub(crate) struct LetteringPlugin;

impl Plugin for LetteringPlugin {
    fn build(&self, app: &mut App) {
        if let Some(mut fonts) = app.world_mut().get_resource_mut::<Assets<Font>>() {
            // The place of the font used where none is named is always free to fill.
            let _ = fonts.insert(AssetId::default(), Font::from_bytes(FONT.to_vec()));
        }
    }
}
