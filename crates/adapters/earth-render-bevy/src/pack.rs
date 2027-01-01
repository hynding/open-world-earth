//! Holds what a mesh says of its corners in less memory.
//!
//! Bevy can do this, and what is made here is the same to the last bit. But
//! it rounds every number with a call that a browser has no instruction for,
//! which took a second of the time a street takes to load.

use bevy::math::Vec3A;

use bevy::mesh::{Mesh, VertexAttributeValues, VertexFormat, octahedral_encode_signed};
use bevy::prelude::{Vec2, Vec3};
use bevy::shape::{Aabb2d, Aabb3d, BoundingVolume};

/// The nearest whole number, away from zero when it is as far to both, of a
/// number that an `i32` can hold.
#[inline]
fn nearest(value: f32) -> i32 {
    let whole = value as i32;
    // This is exact: both are of much the same size.
    let left = value - whole as f32;
    if left >= 0.5 {
        whole + 1
    } else if left <= -0.5 {
        whole - 1
    } else {
        whole
    }
}

#[inline]
fn signed(value: f32) -> i16 {
    nearest(value.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
}

#[inline]
fn unsigned(value: f32) -> u16 {
    nearest(value.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16
}

/// Packs the places of the corners into 8 bytes each, as shares of the box
/// they lie in.
pub(crate) fn pack_positions(mesh: &mut Mesh) {
    let mut place = Mesh::ATTRIBUTE_POSITION;
    let Some(VertexAttributeValues::Float32x3(values)) = mesh.attribute(place) else {
        return;
    };
    let Some(first) = values.first().map(|one| Vec3A::from_array(*one)) else {
        return;
    };
    let (min, max) = values.iter().fold((first, first), |(min, max), one| {
        let one = Vec3A::from_array(*one);
        (one.min(min), one.max(max))
    });
    let within = Aabb3d { min, max };
    let scale = 1.0 / within.half_size();
    let scale = Vec3A::select(scale.is_nan_mask(), Vec3A::ZERO, scale);
    let middle = within.center();
    let packed: Vec<[i16; 4]> = values
        .iter()
        .map(|one| {
            let at = (Vec3A::from_array(*one) - middle) * scale;
            [signed(at.x), signed(at.y), signed(at.z), 0]
        })
        .collect();
    // Only Bevy can write down that a mesh is packed, so it is given one corner to pack.
    mesh.insert_attribute(place, vec![[0.0_f32; 3]]);
    if mesh.compress_positions().is_ok() {
        place.format = VertexFormat::Snorm16x4;
        mesh.insert_attribute(place, VertexAttributeValues::Snorm16x4(packed));
        mesh.final_aabb = Some(within);
    }
}

/// Packs the normals into 4 bytes each.
pub(crate) fn pack_normals(mesh: &mut Mesh) {
    let mut place = Mesh::ATTRIBUTE_NORMAL;
    let Some(VertexAttributeValues::Float32x3(values)) = mesh.attribute(place) else {
        return;
    };
    let packed: Vec<[i16; 2]> = values
        .iter()
        .map(|one| {
            let way = octahedral_encode_signed(Vec3::from_array(*one).normalize());
            [signed(way.x), signed(way.y)]
        })
        .collect();
    mesh.insert_attribute(place, vec![[0.0_f32, 1.0, 0.0]]);
    if mesh.compress_normals().is_ok() {
        place.format = VertexFormat::Snorm16x2;
        mesh.insert_attribute(place, VertexAttributeValues::Snorm16x2(packed));
    }
}

/// Packs the places in a picture into 4 bytes each, as shares of the part of
/// it that is used.
pub(crate) fn pack_uvs(mesh: &mut Mesh) {
    let mut place = Mesh::ATTRIBUTE_UV_0;
    let Some(VertexAttributeValues::Float32x2(values)) = mesh.attribute(place) else {
        return;
    };
    let Some(first) = values.first().map(|one| Vec2::from_array(*one)) else {
        return;
    };
    let (min, max) = values.iter().fold((first, first), |(min, max), one| {
        let one = Vec2::from_array(*one);
        (one.min(min), one.max(max))
    });
    let scale = 1.0 / (max - min);
    let scale = Vec2::select(scale.is_nan_mask(), Vec2::ZERO, scale);
    let packed: Vec<[u16; 2]> = values
        .iter()
        .map(|one| {
            let at = (Vec2::from_array(*one) - min) * scale;
            [unsigned(at.x), unsigned(at.y)]
        })
        .collect();
    mesh.insert_attribute(place, vec![[0.0_f32; 2]]);
    if mesh.compress_uv0().is_ok() {
        place.format = VertexFormat::Unorm16x2;
        mesh.insert_attribute(place, VertexAttributeValues::Unorm16x2(packed));
        mesh.final_uv_ranges[0] = Some(Aabb2d { min, max });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::PrimitiveTopology;
    use ow_math::SeededRng;

    /// A mesh of no shape, whose corners are far apart, close by, in one
    /// place, at the edges of what can be packed and between two steps.
    fn odd_mesh(seed: u64, corners: usize) -> Mesh {
        let mut rng = SeededRng::new(seed);
        let mut any = |most: f64| ((rng.next_f64() * 2.0 - 1.0) * most) as f32;
        let mut places = Vec::new();
        let mut ways = Vec::new();
        let mut pictures = Vec::new();
        for at in 0..corners {
            places.push(match at % 4 {
                0 => [any(300.0), any(2.0), 7.0],
                1 => [any(0.01), any(80.0), 7.0],
                2 => [0.0, -0.0, 7.0],
                _ => [any(8.0).round(), any(8.0).round() * 0.5, 7.0],
            });
            ways.push(match at % 5 {
                0 => [0.0, 1.0, 0.0],
                1 => [-1.0, 0.0, 0.0],
                2 => [0.0, 0.0, -1.0],
                3 => [0.0, 0.0, 0.0],
                _ => [any(1.0), any(1.0), any(1.0)],
            });
            pictures.push(match at % 3 {
                0 => [any(1.0), any(40.0)],
                1 => [0.0, 1.0],
                _ => [any(4.0).round() * 0.25, any(4.0).round() * 0.125],
            });
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, ways)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, pictures)
    }

    fn told(mesh: &Mesh) -> String {
        format!("{mesh:?}")
    }

    #[test]
    fn it_is_packed_as_bevy_packs_it() {
        for (seed, corners) in [(1, 1), (2, 2), (3, 5_000), (4, 70_000)] {
            let mut ours = odd_mesh(seed, corners);
            let mut bevys = ours.clone();
            pack_positions(&mut ours);
            pack_normals(&mut ours);
            pack_uvs(&mut ours);
            bevys.compress_positions().unwrap();
            bevys.compress_normals().unwrap();
            bevys.compress_uv0().unwrap();
            assert!(told(&ours).len() > corners * 10, "nothing is told");
            assert!(told(&ours) == told(&bevys), "{corners} corners");
        }
    }

    #[test]
    fn numbers_go_to_the_nearest_whole_one() {
        for value in [
            0.0_f32,
            0.499_999_97,
            0.5,
            1.5,
            2.5,
            -0.5,
            -0.499_999_97,
            32_766.5,
            65_534.5,
        ] {
            assert_eq!(nearest(value) as f32, value.round(), "{value}");
        }
    }
}
