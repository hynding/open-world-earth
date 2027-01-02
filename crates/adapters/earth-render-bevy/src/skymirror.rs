//! What shining things mirror: the sky as it is now, over a dark ground.
//!
//! The same picture gives the light that comes from all around, so that a thing is lit by
//! the sky and mirrors the one that is drawn.

use bevy::asset::RenderAssetUsages;
use bevy::light::EnvironmentMapLight;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use ow_port_render::EnvironmentDesc;

/// How many texels wide a side of the picture is, and how many smaller ones follow it, for
/// rougher things.
const SIDE: u32 = 32;
const LEVELS: u32 = 6;
/// How bright the ground is beside the sky over it.
const GROUND_SHARE: f32 = 0.2;
/// How high roofs and hills stand round a place, as the sine of the angle, and how bright
/// they are beside the sky behind them.
const SKYLINE_SIN: f32 = 0.1;
const SKYLINE_SHARE: f32 = 0.5;
/// How many texels wide a side of the light from all around is: it is one broad slope.
const AROUND_SIDE: u32 = 8;
/// It is taken as coming from another side when that is off by more than this.
const TURNS_BY: f32 = 0.02;
/// The most of it that may come from one side, so that none is left dark.
const MOST_FROM: f32 = 0.9;
/// The colours are taken as changed when one of them is off by more than this share.
const CHANGES_BY: f32 = 0.02;
/// For how many frames a new picture is on its way to the graphics card, with one to spare.
const ON_ITS_WAY: u32 = 2;
/// The least light there is to divide by.
const LEAST: f32 = 1e-6;
/// The exposure of a picture taken at a setting of 0 is one over this.
const EXPOSURE_AT_0: f32 = 1.2;

/// The colours a picture of the sky was made of: the zenith, the horizon and the light from
/// all around, as shares of what is drawn white.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Colors {
    zenith: Vec3,
    horizon: Vec3,
    around: Vec3,
    /// Where more of that comes from than from elsewhere, and its colour on what faces down
    /// beside that on what faces up. Y is up here.
    from: Vec3,
    below: Vec3,
}

impl Colors {
    fn is_like(&self, other: &Self) -> bool {
        let near = |a: Vec3, b: Vec3| {
            (a - b).abs().max_element() <= CHANGES_BY * a.max_element().max(b.max_element())
        };
        near(self.zenith, other.zenith)
            && near(self.horizon, other.horizon)
            && near(self.around, other.around)
            && near(self.below, other.below)
            && (self.from - other.from).length() <= TURNS_BY
    }

    /// The light from all around on a surface that faces a way of length 1.
    fn lights(&self, way: Vec3) -> Vec3 {
        let below = Vec3::ONE.lerp(self.below, 0.5 - 0.5 * way.y);
        self.around * below * (1.0 + way.dot(self.from))
    }

    /// What is seen in a direction whose upward part is `up`, from nothing below to 1 above.
    fn seen(&self, up: f32) -> Vec3 {
        if up < 0.0 {
            return self.horizon.lerp(self.zenith, 0.5) * GROUND_SHARE;
        }
        let sky = self.horizon.lerp(self.zenith, up.sqrt());
        let clear = ((up - SKYLINE_SIN * 0.7) / (SKYLINE_SIN * 0.6)).clamp(0.0, 1.0);
        sky * (SKYLINE_SHARE + (1.0 - SKYLINE_SHARE) * clear)
    }

    /// The same as something mirrors it that spreads what it mirrors by `wide`, 0 to 1.
    fn blurred(&self, up: f32, wide: f32) -> Vec3 {
        const SAMPLES: i32 = 6;
        let sum: Vec3 = (-SAMPLES..=SAMPLES)
            .map(|step| step as f32 / SAMPLES as f32 * wide)
            .map(|off| self.seen((up + off).clamp(-1.0, 1.0)))
            .sum();
        sum / (2 * SAMPLES + 1) as f32
    }
}

/// The light from all around and what is mirrored, made of some colours.
#[derive(Debug, Clone)]
struct Maps {
    colors: Colors,
    diffuse: Handle<Image>,
    specular: Handle<Image>,
}

impl Maps {
    fn made_of(colors: Colors, images: &mut Assets<Image>) -> Self {
        Self {
            colors,
            diffuse: images.add(cubemap(AROUND_SIDE, 1, &|way, _| colors.lights(way))),
            specular: images.add(cubemap(SIDE, LEVELS, &|way, wide| {
                colors.blurred(way.y, wide)
            })),
        }
    }
}

/// The picture of the sky that is mirrored now, and the one after it with how many frames it
/// has been on its way to the graphics card.
#[derive(Debug, Default)]
pub(crate) struct SkyMirror {
    shown: Option<Maps>,
    next: Option<(Maps, u32)>,
}

impl SkyMirror {
    /// The light of the sky for a camera whose exposure is `ev100`, where `up` is up.
    pub(crate) fn light(
        &mut self,
        images: &mut Assets<Image>,
        environment: &EnvironmentDesc,
        ev100: f32,
        up: Vec3,
    ) -> EnvironmentMapLight {
        // Colours of the sky are given as they are drawn, and light in its own unit.
        let white_cd_m2 = EXPOSURE_AT_0 * ev100.exp2();
        let around_cd_m2 = environment.ambient_lux / std::f32::consts::PI;
        let rotation = Quat::from_rotation_arc(Vec3::Y, up.normalize_or(Vec3::Y));
        let from = environment.ambient_from;
        let from = rotation.inverse() * Vec3::new(from.x, from.y, from.z);
        let colors = Colors {
            zenith: Vec3::from(environment.clear_color),
            horizon: Vec3::from(environment.fog_color),
            around: Vec3::from(environment.ambient_color) * (around_cd_m2 / white_cd_m2.max(LEAST)),
            from: from.clamp_length_max(MOST_FROM),
            below: Vec3::from(environment.ambient_below),
        };
        // All light from around is gone while a picture is not on the card yet, so the one
        // before it stays until then.
        match self.next.take() {
            Some((maps, frames)) if frames >= ON_ITS_WAY => self.shown = Some(maps),
            Some((maps, frames)) => self.next = Some((maps, frames + 1)),
            None => {}
        }
        let shown = self
            .shown
            .get_or_insert_with(|| Maps::made_of(colors, images));
        if self.next.is_none() && !shown.colors.is_like(&colors) {
            self.next = Some((Maps::made_of(colors, images), 0));
        }
        let (diffuse_map, specular_map) = (shown.diffuse.clone(), shown.specular.clone());
        EnvironmentMapLight {
            diffuse_map,
            specular_map,
            intensity: white_cd_m2,
            rotation,
            ..EnvironmentMapLight::default()
        }
    }
}

/// A number from 0 up as the 16 bits of a half-precision float, which pictures of light are
/// made of.
fn half_float(number: f32) -> u16 {
    /// The least number of the usual form, and how many steps there are to 1 below it.
    const USUAL_FROM: f32 = 6.103_515_6e-5;
    const STEPS: f32 = 16_777_216.0;
    const LARGEST: u32 = 0x7bff;
    if number < USUAL_FROM {
        // No number, too, comes out as nothing.
        return (number.max(0.0) * STEPS) as u16;
    }
    // The exponent starts from another place, and there are 13 fewer bits of fraction.
    ((number.to_bits() >> 13) - (112 << 10)).min(LARGEST) as u16
}

/// A picture of all round, of six sides each `side` texels wide and `levels` sizes, in the
/// colours `seen` gives for a way of length 1 and how rough what mirrors it is.
fn cubemap(side: u32, levels: u32, seen: &dyn Fn(Vec3, f32) -> Vec3) -> Image {
    let mut data = Vec::new();
    for face in 0..6 {
        for level in 0..levels {
            let texels = (side >> level).max(1);
            let rough = level as f32 / (levels - 1).max(1) as f32;
            for row in 0..texels {
                for column in 0..texels {
                    let at = |index: u32| (index as f32 + 0.5) / texels as f32 * 2.0 - 1.0;
                    let (across, down) = (at(column), at(row));
                    // The sides are right, left, up, down, behind and ahead: pictures of all
                    // round are seen from outside, so Z is the other way than in the world.
                    let way = match face {
                        0 => Vec3::new(1.0, -down, across),
                        1 => Vec3::new(-1.0, -down, -across),
                        2 => Vec3::new(across, 1.0, -down),
                        3 => Vec3::new(across, -1.0, down),
                        4 => Vec3::new(across, -down, -1.0),
                        _ => Vec3::new(-across, -down, 1.0),
                    };
                    let color = seen(way.normalize_or(Vec3::Y), rough);
                    for part in [color.x, color.y, color.z, 1.0] {
                        data.extend(half_float(part).to_le_bytes());
                    }
                }
            }
        }
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..TextureViewDescriptor::default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> EnvironmentDesc {
        EnvironmentDesc::default()
    }

    #[test]
    fn the_picture_is_made_again_only_when_the_sky_changes() {
        let mut images = Assets::<Image>::default();
        let mut mirror = SkyMirror::default();
        let first = mirror.light(&mut images, &day(), 13.0, Vec3::X);
        let again = mirror.light(&mut images, &day(), 13.0, Vec3::Z);
        assert_eq!(first.specular_map, again.specular_map);
        assert!((again.rotation * Vec3::Y - Vec3::Z).length() < 1e-5);
        let dusk = EnvironmentDesc {
            clear_color: [0.1, 0.1, 0.2],
            ..day()
        };
        let later = mirror.light(&mut images, &dusk, 13.0, Vec3::X);
        // The one before it is shown until the new one is on the card.
        assert_eq!(first.specular_map, later.specular_map);
        let mut shown = || mirror.light(&mut images, &dusk, 13.0, Vec3::X);
        for _ in 0..ON_ITS_WAY {
            assert_eq!(shown().specular_map, first.specular_map);
        }
        assert_ne!(shown().specular_map, first.specular_map);
    }

    #[test]
    fn light_is_written_as_half_floats() {
        for (number, bits) in [(0.0, 0), (1.0, 0x3c00), (0.5, 0x3800), (2.5, 0x4100)] {
            assert_eq!(half_float(number), bits);
        }
        assert_eq!(half_float(1e9), 0x7bff);
        assert_eq!(half_float(-1.0), 0);
        assert_eq!(half_float(3e-5), 503);
    }

    #[test]
    fn the_sky_is_over_a_darker_ground_and_every_size_is_there() {
        let colors = Colors {
            zenith: Vec3::new(0.3, 0.5, 0.9),
            horizon: Vec3::new(0.8, 0.8, 0.9),
            around: Vec3::ONE,
            from: Vec3::new(0.0, 0.2, -0.3),
            below: Vec3::new(1.2, 1.0, 0.7),
        };
        // More from above and from ahead, and warmer from below.
        let lights = |x: f32, y: f32, z: f32| colors.lights(Vec3::new(x, y, z));
        assert!(lights(0.0, 1.0, 0.0).abs_diff_eq(Vec3::splat(1.2), 1e-5));
        assert!(lights(0.0, 0.0, -1.0).y > 1.8 * lights(0.0, 0.0, 1.0).y);
        assert!(lights(0.0, -1.0, 0.0).x > 1.6 * lights(0.0, -1.0, 0.0).z);
        assert!(colors.seen(1.0).abs_diff_eq(colors.zenith, 1e-5));
        assert!(colors.seen(-0.5).z < 0.3 * colors.seen(0.5).z);
        // Rough things mirror less of the edge between them.
        let edge = |wide: f32| colors.blurred(0.2, wide).z - colors.blurred(-0.2, wide).z;
        assert!(edge(1.0) < 0.5 * edge(0.0));
        let image = cubemap(4, 3, &|_, _| Vec3::ONE);
        assert_eq!(
            image.data.map(|data| data.len()),
            Some(6 * (16 + 4 + 1) * 8)
        );
    }
}
