//! Sends meshes that are packed for Bevy to another copy of this program, as bytes.
//!
//! A page has helpers that build what there is to see. They share no memory with it, and a mesh
//! can be packed by whoever built it: then the page only takes the bytes over.

use crate::render_port::Packed;
use bevy::asset::RenderAssetUsages;
use bevy::math::Vec3A;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::prelude::Vec2;
use bevy::shape::{Aabb2d, Aabb3d};
use ow_port_render::{MeshSender, ReadyMesh};

/// How packed meshes are sent.
pub(crate) const SENDER: MeshSender = MeshSender { pack, unpack };

/// Whether corners have a thing, and if so whether it is packed.
#[derive(Clone, Copy, PartialEq)]
enum Has {
    No,
    Plain,
    Packed,
}

impl Has {
    const ALL: [Self; 3] = [Self::No, Self::Plain, Self::Packed];
}

/// The mesh as bytes, the least of each number first: what it takes, how much there is of it
/// and how it is packed, and then all corners and the indices. Meshes brighter than white are
/// few and small, and go as they are.
fn pack(ready: &ReadyMesh) -> Option<Vec<u8>> {
    let Packed { mesh, triangles } = ready.own_ref()?;
    let places = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?;
    let ways = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?;
    let pictures = mesh.attribute(Mesh::ATTRIBUTE_UV_0);
    let colors = mesh.attribute(Mesh::ATTRIBUTE_COLOR);
    let place_is = match places {
        VertexAttributeValues::Float32x3(_) => Has::Plain,
        VertexAttributeValues::Snorm16x4(_) => Has::Packed,
        _ => return None,
    };
    let picture_is = match pictures {
        None => Has::No,
        Some(VertexAttributeValues::Float32x2(_)) => Has::Plain,
        Some(VertexAttributeValues::Unorm16x2(_)) => Has::Packed,
        _ => return None,
    };
    let color_is = match colors {
        None => Has::No,
        Some(VertexAttributeValues::Unorm10_10_10_2(_)) => Has::Packed,
        _ => return None,
    };
    let is_usual = matches!(ways, VertexAttributeValues::Snorm16x2(_))
        && mesh.attributes().count() == 2 + [pictures, colors].iter().flatten().count();
    let box_around = mesh.final_aabb.filter(|_| place_is == Has::Packed);
    let used = mesh.final_uv_ranges[0].filter(|_| picture_is == Has::Packed);
    if !is_usual || box_around != mesh.final_aabb || used != mesh.final_uv_ranges[0] {
        return None;
    }
    let (index_is, indices) = match mesh.indices()? {
        Indices::U16(_) => (Has::Packed, mesh.get_index_buffer_bytes()?),
        Indices::U32(_) => (Has::Plain, mesh.get_index_buffer_bytes()?),
    };
    let mut bytes =
        Vec::with_capacity(mesh.get_vertex_buffer_size() + indices.len() + LONGEST_HEAD);
    bytes.extend(ready.bytes().to_le_bytes());
    bytes.extend(triangles.to_le_bytes());
    bytes.extend(u32::try_from(mesh.count_vertices()).ok()?.to_le_bytes());
    bytes.extend([place_is, picture_is, color_is, index_is].map(|has| has as u8));
    if let Some(Aabb3d { min, max }) = box_around {
        bytes.extend(
            [min, max]
                .iter()
                .flat_map(|at| at.to_array())
                .flat_map(f32::to_le_bytes),
        );
    }
    if let Some(Aabb2d { min, max }) = used {
        bytes.extend(
            [min, max]
                .iter()
                .flat_map(|at| at.to_array())
                .flat_map(f32::to_le_bytes),
        );
    }
    for values in [Some(places), Some(ways), pictures, colors]
        .into_iter()
        .flatten()
    {
        bytes.extend_from_slice(values.get_bytes());
    }
    bytes.extend_from_slice(indices);
    Some(bytes)
}

/// The most bytes that come before the corners.
const LONGEST_HEAD: usize = 64;

/// What is left of some bytes to read.
struct Left<'a>(&'a [u8]);

impl<'a> Left<'a> {
    /// So many items of `N` bytes, each turned into a number or several.
    fn many<const N: usize, T>(&mut self, count: usize, of: fn([u8; N]) -> T) -> Option<Vec<T>> {
        let (these, rest) = self.0.split_at_checked(count.checked_mul(N)?)?;
        self.0 = rest;
        Some(these.as_chunks::<N>().0.iter().copied().map(of).collect())
    }

    fn one<const N: usize>(&mut self) -> Option<&'a [u8; N]> {
        let (one, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(one)
    }

    fn numbers<const N: usize>(&mut self) -> Option<[f32; N]> {
        self.many(N, f32::from_le_bytes)?.try_into().ok()
    }
}

/// Two bytes at `at` of some, which are as many as the type says.
fn pair<const N: usize>(bytes: &[u8; N], at: usize) -> [u8; 2] {
    [bytes[at], bytes[at + 1]]
}

fn four<const N: usize>(bytes: &[u8; N], at: usize) -> [u8; 4] {
    [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]
}

/// The mesh that [`pack`] wrote.
fn unpack(bytes: &[u8]) -> Option<ReadyMesh> {
    let mut left = Left(bytes);
    let takes = u64::from_le_bytes(*left.one()?);
    let triangles = u64::from_le_bytes(*left.one()?);
    let corners = u32::from_le_bytes(*left.one()?) as usize;
    let [place_is, picture_is, color_is, index_is] = left
        .one::<4>()?
        .map(|has| Has::ALL.get(usize::from(has)).copied());
    let box_around = match place_is? {
        Has::Packed => {
            let [a, b, c, d, e, f] = left.numbers()?;
            let (min, max) = (Vec3A::new(a, b, c), Vec3A::new(d, e, f));
            Some(Aabb3d { min, max })
        }
        _ => None,
    };
    let used = match picture_is? {
        Has::Packed => {
            let [a, b, c, d] = left.numbers()?;
            let (min, max) = (Vec2::new(a, b), Vec2::new(c, d));
            Some(Aabb2d { min, max })
        }
        _ => None,
    };
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    let (mut place, mut way) = (Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL);
    let mut picture = Mesh::ATTRIBUTE_UV_0;
    // Only Bevy can write down that a mesh is packed, so it is given one corner to pack.
    if box_around.is_some() {
        let places = left.many(corners, |at: [u8; 8]| {
            [0, 2, 4, 6].map(|side| i16::from_le_bytes(pair(&at, side)))
        })?;
        mesh.insert_attribute(place, vec![[0.0_f32; 3]]);
        mesh.compress_positions().ok()?;
        place.format = VertexFormat::Snorm16x4;
        mesh.insert_attribute(place, VertexAttributeValues::Snorm16x4(places));
    } else {
        let places = left.many(corners, |at: [u8; 12]| {
            [0, 4, 8].map(|side| f32::from_le_bytes(four(&at, side)))
        })?;
        mesh.insert_attribute(place, places);
    }
    mesh.final_aabb = box_around;
    let ways = left.many(corners, |way: [u8; 4]| {
        [0, 2].map(|side| i16::from_le_bytes(pair(&way, side)))
    })?;
    mesh.insert_attribute(way, vec![[0.0_f32, 1.0, 0.0]]);
    mesh.compress_normals().ok()?;
    way.format = VertexFormat::Snorm16x2;
    mesh.insert_attribute(way, VertexAttributeValues::Snorm16x2(ways));
    match picture_is? {
        Has::No => {}
        Has::Plain => {
            let pictures = left.many(corners, |at: [u8; 8]| {
                [0, 4].map(|side| f32::from_le_bytes(four(&at, side)))
            })?;
            mesh.insert_attribute(picture, pictures);
        }
        Has::Packed => {
            let pictures = left.many(corners, |at: [u8; 4]| {
                [0, 2].map(|side| u16::from_le_bytes(pair(&at, side)))
            })?;
            mesh.insert_attribute(picture, vec![[0.0_f32; 2]]);
            mesh.compress_uv0().ok()?;
            picture.format = VertexFormat::Unorm16x2;
            mesh.insert_attribute(picture, VertexAttributeValues::Unorm16x2(pictures));
        }
    }
    mesh.final_uv_ranges[0] = used;
    if color_is? == Has::Packed {
        let colors = left.many(corners, u32::from_le_bytes)?;
        let colors = VertexAttributeValues::Unorm10_10_10_2(colors);
        mesh.insert_attribute(crate::apply::TEN_BIT_COLOR, colors);
    }
    let indices = usize::try_from(triangles).ok()?.checked_mul(3)?;
    mesh.insert_indices(if index_is? == Has::Packed {
        Indices::U16(left.many(indices, u16::from_le_bytes)?)
    } else {
        Indices::U32(left.many(indices, u32::from_le_bytes)?)
    });
    left.0.is_empty().then(|| {
        let mesh = Box::new(mesh);
        ReadyMesh::own(takes, Packed { mesh, triangles })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_port::packed_ahead;
    use ow_port_render::MeshData;

    fn mesh(corners: u32) -> MeshData {
        let along = |n: u32| n as f32 * 0.37;
        MeshData {
            positions: (0..corners)
                .map(|n| [along(n), along(n % 7), 3.0])
                .collect(),
            normals: vec![[0.0, 0.6, 0.8]; corners as usize],
            uvs: (0..corners).map(|n| [(n % 5) as f32 * 0.2, 0.5]).collect(),
            colors: vec![[0.2, 0.4, 0.6, 1.0]; corners as usize],
            indices: (0..corners - 2).flat_map(|n| [n, n + 1, n + 2]).collect(),
        }
    }

    #[test]
    fn a_packed_mesh_comes_back_to_the_last_bit() {
        let plain = mesh(40);
        let metres = MeshData {
            uvs: plain.uvs.iter().map(|[u, v]| [u * 90.0, *v]).collect(),
            ..plain.clone()
        };
        let bare = MeshData {
            uvs: Vec::new(),
            colors: Vec::new(),
            ..plain.clone()
        };
        let large = mesh(70_000);
        for (data, within_m) in [
            (plain.clone(), 0.005),
            (plain, 0.0),
            (metres, 0.005),
            (bare, 0.0),
            (large, 1.0),
        ] {
            let sent = packed_ahead(data, within_m);
            let bytes = pack(&sent).unwrap();
            let come = unpack(&bytes).unwrap();
            assert_eq!(come.bytes(), sent.bytes());
            let [sent, come] = [sent, come].map(|one| one.into_own::<Packed>().unwrap());
            assert_eq!(come.triangles, sent.triangles);
            assert!(*come.mesh == *sent.mesh);
            assert!(format!("{:?}", come.mesh) == format!("{:?}", sent.mesh));
            for broken in [&bytes[..bytes.len() - 1], &bytes[..30], &[]] {
                assert!(unpack(broken).is_none());
            }
        }
    }

    #[test]
    fn a_flame_goes_as_it_was() {
        let mut flame = mesh(12);
        flame.colors.fill([6.0, 2.0, 0.1, 1.0]);
        assert!(pack(&packed_ahead(flame, 0.005)).is_none());
    }
}
