//! Drawing the scene with fewer dots than the window has.
//!
//! What a frame costs a graphics card goes mostly by how many dots it works out, and a window
//! on a large or a fine screen has very many. The scene can be drawn into a smaller picture that
//! is then enlarged under the interface, whose words keep all their dots. At a share of 1 there
//! is no such picture, and nothing is spent on it.

use bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening;
use bevy::asset::RenderAssetUsages;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::PrimaryWindow;

/// How much the edges in a picture that is to be enlarged are brought out, 0 to 1.
const BROUGHT_OUT: f32 = 0.35;
/// The smallest side a picture may have, in dots.
const LEAST_PX: u32 = 16;

/// How many of the window's dots the scene is drawn with.
#[derive(Resource)]
pub(crate) struct Sharpness {
    /// The share along each side, above 0 and up to 1.
    pub(crate) share: f32,
    /// The picture the scene is drawn into, where that is less than 1.
    enlarged: Option<Enlarged>,
}

impl Default for Sharpness {
    fn default() -> Self {
        Self {
            share: 1.0,
            enlarged: None,
        }
    }
}

/// A picture that is enlarged to fill the window.
struct Enlarged {
    size_px: UVec2,
    /// What shows it, and the camera that sees that and the interface.
    shown: Entity,
    camera: Entity,
}

/// The size of the picture for a window of `window_px`, or `None` where it would be as large.
fn picture_px(window_px: UVec2, share: f32) -> Option<UVec2> {
    let side = |dots: u32| ((dots as f32 * share).round() as u32).max(LEAST_PX);
    let size_px = UVec2::new(side(window_px.x), side(window_px.y));
    (share < 1.0 && size_px.x < window_px.x && size_px.y < window_px.y).then_some(size_px)
}

/// An empty picture to draw the scene into.
fn picture(size_px: UVec2) -> Image {
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut picture = Image::new_target_texture(size_px.x, size_px.y, format, None);
    picture.asset_usage = RenderAssetUsages::RENDER_WORLD;
    picture.sampler = ImageSampler::linear();
    picture
}

/// Has the scene drawn into the window, or into a picture as large as is asked for.
pub(crate) fn sharpen(
    mut sharpness: ResMut<Sharpness>,
    window: Single<&Window, With<PrimaryWindow>>,
    scene: Query<Entity, With<Camera3d>>,
    mut pictures: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let Ok(scene) = scene.single() else {
        return;
    };
    let window_px = UVec2::new(window.physical_width(), window.physical_height());
    let size_px = picture_px(window_px, sharpness.share);
    if size_px == sharpness.enlarged.as_ref().map(|now| now.size_px) {
        return;
    }
    let before = sharpness.enlarged.take();
    let Some(size_px) = size_px else {
        if let Some(before) = before {
            commands.entity(before.shown).despawn();
            commands.entity(before.camera).despawn();
        }
        commands
            .entity(scene)
            .insert(RenderTarget::default())
            .remove::<ContrastAdaptiveSharpening>();
        return;
    };
    let picture = pictures.add(picture(size_px));
    commands.entity(scene).insert((
        RenderTarget::Image(ImageRenderTarget {
            handle: picture.clone(),
            scale_factor: 1.0,
        }),
        ContrastAdaptiveSharpening {
            sharpening_strength: BROUGHT_OUT,
            ..ContrastAdaptiveSharpening::default()
        },
    ));
    let (shown, camera) = match before {
        Some(before) => {
            commands
                .entity(before.shown)
                .insert(ImageNode::new(picture.clone()));
            (before.shown, before.camera)
        }
        None => {
            let shown = commands.spawn((
                ImageNode::new(picture.clone()),
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..Node::default()
                },
                // Under every word and picture of the interface.
                GlobalZIndex(-1),
            ));
            let shown = shown.id();
            let camera = commands.spawn((
                Camera2d,
                Camera {
                    // After the scene.
                    order: 1,
                    clear_color: ClearColorConfig::Custom(Color::BLACK),
                    ..Camera::default()
                },
                Msaa::Off,
            ));
            (shown, camera.id())
        }
    };
    sharpness.enlarged = Some(Enlarged {
        size_px,
        shown,
        camera,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_only_made_where_it_has_fewer_dots() {
        let window = UVec2::new(1920, 1080);
        assert_eq!(picture_px(window, 1.0), None);
        assert_eq!(picture_px(window, 0.5), Some(UVec2::new(960, 540)));
        assert_eq!(picture_px(UVec2::new(16, 9), 0.5), None);
    }
}
