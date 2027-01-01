//! Meshes out of flat faces with many corners, as maps and city models have
//! them, each thing at its place.

use crate::too_large;
use ow_geo::{Geodetic, LocalFrame};
use ow_math::polygon::triangulate_around;
use ow_math::{DVec3, Transform, Vec3};
use ow_port_import::{Around, Origin};
use ow_port_models::{
    ModelData, ModelError, ModelLimits, ModelMaterial, ModelNode, ModelPrimitive,
};
use ow_port_render::{MaterialDesc, MeshData};

/// What a face is part of, which says how it looks where the file does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Part {
    /// A wall, or what nothing is said of.
    #[default]
    Wall,
    Roof,
    Ground,
    /// A window or a door.
    Opening,
}

impl Part {
    /// Its colour, linear red, green, blue and alpha.
    fn color(self) -> [f32; 4] {
        match self {
            Self::Wall => [0.58, 0.53, 0.45, 1.0],
            Self::Roof => [0.27, 0.16, 0.12, 1.0],
            Self::Ground => [0.3, 0.3, 0.29, 1.0],
            Self::Opening => [0.06, 0.09, 0.12, 1.0],
        }
    }
}

/// How rough what comes of faces without a look of their own is, 0 to 1.
const ROUGHNESS: f32 = 0.9;
/// The steepest a face may be to count as a roof where nothing says what it is:
/// how much of its normal points up.
const ROOF_FROM: f64 = 0.5;

/// A flat face: its edge and the holes in it, each once round without the first
/// corner again.
#[derive(Debug, Clone, Default)]
pub(crate) struct Face<P> {
    pub(crate) part: Option<Part>,
    pub(crate) rings: Vec<Vec<P>>,
}

/// Something of its own, such as a building.
#[derive(Debug, Clone)]
pub(crate) struct Thing<P> {
    pub(crate) name: String,
    pub(crate) faces: Vec<Face<P>>,
}

/// Where the places of a map are in a model: metres east, up and south.
pub(crate) struct Ground {
    frame: LocalFrame,
    pub(crate) origin: Origin,
}

impl Ground {
    /// The ground round a place, at a height in metres over the ellipsoid.
    pub(crate) fn at(latitude_deg: f64, longitude_deg: f64, height_m: f64) -> Self {
        let here = Geodetic::from_degrees(latitude_deg, longitude_deg, height_m);
        Self {
            frame: LocalFrame::at(here),
            origin: Origin {
                latitude_deg,
                longitude_deg,
            },
        }
    }

    pub(crate) fn of(around: &Around) -> Self {
        Self::at(around.latitude_deg, around.longitude_deg, 0.0)
    }

    pub(crate) fn place(&self, at: &Geodetic) -> DVec3 {
        self.frame.to_local(at.to_ecef())
    }

    pub(crate) fn frame(&self) -> &LocalFrame {
        &self.frame
    }
}

/// How far two places are apart along the ground, in metres.
pub(crate) fn along_the_ground(at: DVec3) -> f64 {
    at.x.hypot(at.z)
}

/// Makes a model of things made of faces.
pub(crate) struct Builder {
    limits: ModelLimits,
    vertices: usize,
    indices: usize,
    model: ModelData,
}

/// The normal of a ring, as long as twice its area.
fn twice_the_area(ring: &[DVec3]) -> DVec3 {
    let Some(first) = ring.first().copied() else {
        return DVec3::ZERO;
    };
    let pairs = ring.iter().zip(ring.iter().skip(1));
    pairs.fold(DVec3::ZERO, |sum, (a, b)| {
        sum + (*a - first).cross(*b - first)
    })
}

impl Builder {
    pub(crate) fn new(limits: ModelLimits) -> Self {
        let material = ModelMaterial {
            desc: MaterialDesc {
                roughness: ROUGHNESS,
                ..MaterialDesc::default()
            },
            ..ModelMaterial::default()
        };
        Self {
            limits,
            vertices: 0,
            indices: 0,
            model: ModelData {
                materials: vec![material],
                ..ModelData::default()
            },
        }
    }

    /// Adds a thing whose corners are in metres. Faces with no area are left
    /// out, and a thing without any other.
    pub(crate) fn add(&mut self, thing: &Thing<DVec3>) -> Result<(), ModelError> {
        let mut corners = thing.faces.iter().flat_map(|face| &face.rings).flatten();
        let Some(foot) = corners.next().copied() else {
            return Ok(());
        };
        let mut mesh = MeshData::default();
        for face in &thing.faces {
            let Some(edge) = face.rings.first() else {
                continue;
            };
            let normal = twice_the_area(edge);
            let long = normal.length();
            if !long.is_finite() || long < 1e-6 {
                continue;
            }
            let normal = normal * (1.0 / long);
            // Two directions along the face, so that what runs one way round the
            // normal does so as seen from it.
            let level = if normal.y.abs() < 0.9 {
                DVec3::Y
            } else {
                DVec3::X
            };
            let right = level.cross(normal);
            let right = right * (1.0 / right.length());
            let up = normal.cross(right);
            let flat: Vec<Vec<(f64, f64)>> = (face.rings.iter())
                .map(|ring| {
                    let along = |at: &DVec3| ((*at - foot).dot(right), (*at - foot).dot(up));
                    ring.iter().map(along).collect()
                })
                .collect();
            let rings: Vec<&[(f64, f64)]> = flat.iter().map(Vec::as_slice).collect();
            let triangles = triangulate_around(&rings);
            if triangles.is_empty() {
                continue;
            }
            let part = face.part.unwrap_or(if normal.y > ROOF_FROM {
                Part::Roof
            } else {
                Part::Wall
            });
            let first = mesh.positions.len() as u32;
            for at in face.rings.iter().flatten() {
                mesh.positions.push((*at - foot).as_vec3().to_array());
                mesh.normals.push(normal.as_vec3().to_array());
                mesh.colors.push(part.color());
            }
            let corners = triangles.iter().flatten();
            mesh.indices.extend(corners.map(|it| first + *it as u32));
        }
        self.mesh(&thing.name, foot, mesh, Some(0))
    }

    /// Adds a mesh as a thing, unless there is nothing in it.
    fn mesh(
        &mut self,
        name: &str,
        foot: DVec3,
        mesh: MeshData,
        material: Option<usize>,
    ) -> Result<(), ModelError> {
        if mesh.indices.is_empty() || !foot.is_finite() {
            return Ok(());
        }
        self.vertices += mesh.positions.len();
        self.indices += mesh.indices.len();
        if self.vertices > self.limits.max_vertices
            || self.indices > self.limits.max_indices()
            || self.model.nodes.len() >= self.limits.max_nodes
        {
            return Err(too_large(format!(
                "more than {} corners or {} things: take a smaller part of it",
                self.limits.max_vertices, self.limits.max_nodes
            )));
        }
        // What is too far from its own first corner to be a number is no thing.
        if mesh.validate().is_err() {
            return Ok(());
        }
        self.model.nodes.push(ModelNode {
            name: name.to_owned(),
            local_transform: Transform {
                translation: foot,
                scale: Vec3::ONE,
                ..Transform::IDENTITY
            },
            primitives: vec![ModelPrimitive {
                mesh,
                material,
                ..ModelPrimitive::default()
            }],
            ..ModelNode::default()
        });
        Ok(())
    }

    pub(crate) fn finish(self) -> ModelData {
        self.model
    }
}
