//! The letters text is drawn with.

use bevy::asset::{AssetId, Assets, Handle};
use bevy::prelude::{App, Plugin, Resource};
use bevy::text::{Font, FontSource};

/// Fira Mono, by Mozilla and Telefonica, under the SIL Open Font License 1.1, which is
/// beside it. The engine's own is the same face with the letters of English alone.
const FONT: &[u8] = include_bytes!("../assets/FiraMono-Medium.ttf");

/// Noto Sans Arabic, by the Noto project's authors, under the SIL Open Font License 1.1,
/// which is beside it: its letters of the Arabic block alone, at the medium weight.
const ARABIC_FONT: &[u8] = include_bytes!("../assets/NotoSansArabic-Medium.ttf");

/// Unseen, and has the line it begins be laid out from the right.
const FROM_THE_RIGHT: char = '\u{200f}';

/// The letters a line of text is drawn with.
#[derive(Resource, Default)]
pub(crate) struct Letters {
    arabic: Handle<Font>,
}

impl Letters {
    /// The fonts of a line, the first that has a letter drawing it, and the line
    /// itself. One in Arabic runs from the right even where a name begins it.
    pub(crate) fn of(&self, line: &str) -> (FontSource, String) {
        if line.chars().any(is_arabic) {
            let fonts = [Handle::default(), self.arabic.clone()].map(FontSource::Handle);
            (
                FontSource::List(fonts.into()),
                format!("{FROM_THE_RIGHT}{line}"),
            )
        } else {
            (FontSource::default(), line.to_owned())
        }
    }
}

fn is_arabic(letter: char) -> bool {
    matches!(letter, '\u{600}'..='\u{6ff}')
}

/// Has all text that names no font drawn with [`FONT`], and keeps the others.
pub(crate) struct LetteringPlugin;

impl Plugin for LetteringPlugin {
    fn build(&self, app: &mut App) {
        let mut letters = Letters::default();
        if let Some(mut fonts) = app.world_mut().get_resource_mut::<Assets<Font>>() {
            // The place of the font used where none is named is always free to fill.
            let _ = fonts.insert(AssetId::default(), Font::from_bytes(FONT.to_vec()));
            letters.arabic = fonts.add(Font::from_bytes(ARABIC_FONT.to_vec()));
        }
        app.insert_resource(letters);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_line_in_arabic_asks_for_arabic_letters() {
        let letters = Letters::default();
        assert_eq!(
            letters.of("Tidepool, 20 C"),
            (FontSource::default(), "Tidepool, 20 C".to_owned())
        );
        let (fonts, line) = letters.of("Tidepool \u{645}\u{641}\u{62a}\u{648}\u{62d}");
        assert!(matches!(fonts, FontSource::List(fonts) if fonts.len() == 2));
        assert!(line.starts_with(FROM_THE_RIGHT));
    }
}
