//! Shaders that give no other name to a picture or to the way it is read.
//!
//! Bevy's lit material says `let texture = base_color_texture;`, which the standard for
//! shaders allows only as an extra that a browser may lack. Safari does, and refuses the whole
//! shader, so that nothing is drawn. In a page the picture's own name is put wherever the
//! other name stands, before a shader is made from the text.

use crate::composing::is_made_beside;
use bevy::prelude::*;
use bevy::shader::{Shader, Source};
use std::borrow::Cow;

/// What begins the part of a text that is for cards that take pictures by number. No page has
/// one.
const BY_NUMBER: &str = "@if(BINDLESS)";
/// What begins the part that is for all the others.
const OTHERWISE: &str = "@else";

/// Has shaders looked through as they come.
pub(crate) struct UnnamedPlugin;

impl Plugin for UnnamedPlugin {
    fn build(&self, app: &mut App) {
        // After Bevy has told of what was loaded, and before it is taken to be drawn with.
        app.add_systems(Last, use_own_names);
    }
}

pub(crate) fn use_own_names(
    mut came: MessageReader<AssetEvent<Shader>>,
    mut shaders: ResMut<Assets<Shader>>,
) {
    for event in came.read() {
        let AssetEvent::Added { id } = event else {
            continue;
        };
        let shader = shaders.get(*id).filter(|shader| !is_made_beside(shader));
        let text = match shader.map(|shader| &shader.source) {
            Some(Source::Wesl(text) | Source::Wgsl(text)) => {
                let bare = without_remarks(text);
                Some(with_own_names(&bare).unwrap_or(bare))
            }
            _ => None,
        };
        // It is on its way already, so nobody has to be told that it changed.
        if let Some(text) = text
            && let Some(shader) = shaders.get_mut_untracked(*id)
        {
            match &mut shader.source {
                Source::Wesl(source) | Source::Wgsl(source) => *source = Cow::Owned(text),
                _ => {}
            }
        }
    }
}

/// The text without the lines that only the people who wrote it need. It is read anew for each
/// way of drawing, and a third of Bevy's is remarks.
fn without_remarks(text: &str) -> String {
    let mut bare = String::with_capacity(text.len());
    for line in text.lines() {
        let words = line.trim_start();
        if !words.is_empty() && !words.starts_with("//") {
            bare.push_str(line);
            bare.push('\n');
        }
    }
    bare
}

/// The other name a line gives to a picture or a sampler, and the thing's own name.
fn naming(line: &str) -> Option<(&str, &str)> {
    let (name, own) = line
        .trim()
        .strip_prefix("let ")?
        .strip_suffix(';')?
        .split_once(" = ")?;
    let is_plain = own
        .chars()
        .all(|letter| letter.is_alphanumeric() || letter == '_' || letter == ':');
    let is_picture = own.ends_with("_texture") || own.ends_with("_sampler");
    (is_plain && is_picture).then_some((name, own))
}

/// How many lines, from the first of `lines`, choose between a name for a picture by number
/// and one for a picture by itself. The last of them is a [`naming`].
fn choice(lines: &[&str]) -> Option<usize> {
    let (first, rest) = lines.split_first()?;
    if first.trim() != BY_NUMBER || !rest.first()?.trim().starts_with("let ") {
        return None;
    }
    let end = rest.iter().position(|line| line.trim().ends_with(';'))?;
    let named = rest.get(end + 2)?;
    (rest.get(end + 1)?.trim() == OTHERWISE && naming(named).is_some()).then_some(end + 4)
}

/// `line` with `own` wherever `name` stands as a word of its own.
fn put(line: &str, name: &str, own: &str) -> String {
    let in_word = |letter: char| letter.is_alphanumeric() || letter == '_';
    let mut done = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((before, after)) = rest.split_once(name) {
        done.push_str(before);
        let goes_on = done.ends_with(|letter| in_word(letter) || letter == '.' || letter == ':');
        let is_whole = !goes_on && !after.starts_with(|letter| in_word(letter) || letter == ':');
        done.push_str(if is_whole { own } else { name });
        rest = after;
    }
    done.push_str(rest);
    done
}

/// The text of a shader with every picture and sampler under its own name, or nothing where
/// that is how it is already.
fn with_own_names(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut names: Vec<(&str, &str)> = Vec::new();
    let mut done = String::with_capacity(text.len());
    let mut changed = false;
    let mut at = 0;
    while let Some(line) = lines.get(at) {
        let taken = lines.get(at..).and_then(choice).unwrap_or(1);
        if let Some((name, own)) = lines.get(at + taken - 1).and_then(|line| naming(line)) {
            names.retain(|(known, _)| *known != name);
            names.push((name, own));
            changed = true;
        } else {
            // The names of a function end with it.
            if line.starts_with('}') {
                names.clear();
            }
            let line = names.iter().fold((*line).to_owned(), |line, (name, own)| {
                put(&line, name, own)
            });
            done.push_str(&line);
            done.push('\n');
        }
        at += taken;
    }
    changed.then_some(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::io::embedded::EmbeddedAssetRegistry;

    #[test]
    fn a_picture_is_read_under_its_own_name() {
        let text = "fn a() {
    @if(BINDLESS)
    let texture = pictures[
        numbers[slot].color];
    @else
    let texture = bindings::color_texture;
    let sampler_ = bindings::color_sampler;
    let c = textureSample(texture, sampler_, my.texture, texture_b);
}
fn b(texture: f32) -> f32 { return texture; }
";
        let wanted = "fn a() {
    let c = textureSample(bindings::color_texture, bindings::color_sampler, my.texture, texture_b);
}
fn b(texture: f32) -> f32 { return texture; }
";
        assert_eq!(with_own_names(text).as_deref(), Some(wanted));
        assert_eq!(with_own_names(wanted), None);
    }

    #[test]
    fn remarks_are_left_out_and_nothing_else() {
        let text = "// What it is.\n@if(A)\n  /// More.\n\n  fn a() {\n    b(); // c\n  }\n";
        assert_eq!(
            without_remarks(text),
            "@if(A)\n  fn a() {\n    b(); // c\n  }\n"
        );
    }

    /// Fails when a new version of Bevy names its pictures in a way this does not know.
    #[test]
    fn no_shader_of_the_lit_material_names_a_picture_anew() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Shader>()
            .init_asset_loader::<bevy::shader::ShaderLoader>();
        app.add_plugins((
            bevy::image::ImagePlugin::default(),
            bevy::mesh::MeshPlugin,
            bevy::pbr::PbrPlugin::default(),
            UnnamedPlugin,
        ));
        assert!(app.world().contains_resource::<EmbeddedAssetRegistry>());
        let wanted = ["pbr_fragment", "pbr_prepass", "pbr_prepass_functions"];
        let has = |app: &App, name: &str| {
            let shaders = app.world().resource::<Assets<Shader>>();
            shaders
                .iter()
                .any(|(_, shader)| shader.path.contains(&format!("/{name}.")))
        };
        for _ in 0..2_000 {
            app.update();
            if wanted.iter().all(|name| has(&app, name)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        for name in wanted {
            assert!(has(&app, name), "Bevy has no shader {name} any more");
        }
        app.update();
        let mut sampled = 0;
        for (_, shader) in app.world().resource::<Assets<Shader>>().iter() {
            let text = shader.source.as_str();
            sampled += usize::from(text.contains("(pbr_bindings::base_color_texture,"));
            for line in text.lines().filter(|line| line.trim().starts_with("let ")) {
                let end = line.trim_end().trim_end_matches(';');
                assert!(
                    !end.ends_with("_texture") && !end.ends_with("_sampler"),
                    "{}: {line}",
                    shader.path
                );
            }
        }
        assert!(sampled > 0, "the lit material's shader is not among them");
    }
}
