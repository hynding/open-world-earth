//! Shapes of colliders, and how heavy and how solid they make a body.

use crate::units::{jolt, jolt_turn, refused, vec3};
use ow_math::{Quat, Vec3};
use ow_port_physics::{ColliderDesc, PhysicsError, ReadyShape, Shape, ShapeMaker};
use oxijolt::{CompoundChild, MeshSettings};
use std::sync::Arc;

/// The mass Jolt gives a cubic metre of every shape, in kilograms.
const JOLT_DENSITY_KG_M3: f32 = 1000.0;
/// What is solid in a compound, as Jolt's queries ask for it.
const SOLID: u32 = 0;
/// What only reports overlaps.
const SENSOR: u32 = 1;
/// The children of a compound that rays and sweeps stop at.
pub const SOLID_ONLY: u32 = 1 << SOLID;
/// How far a balance point may be from where Jolt puts it before it is moved, in metres.
const SAME_POINT_M: f32 = 1.0e-5;

/// A shape Jolt has worked out.
#[derive(Clone)]
pub struct Worked {
    pub shape: Arc<oxijolt::Shape>,
    /// It has no inside: nothing that is pushed about can have it.
    pub is_mesh: bool,
}

/// What a collider's surface is like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skin {
    pub friction: f32,
    pub restitution: f32,
    pub sensor: bool,
    /// It is made of triangles that are solid from both sides, with no inside.
    pub is_mesh: bool,
}

/// One collider on a body.
#[derive(Clone)]
pub struct Part {
    /// The identifier the port gave it.
    pub id: u64,
    pub worked: Worked,
    pub offset_m: Vec3,
    pub turn: Quat,
    pub density_kg_m3: f32,
    pub skin: Skin,
}

impl Part {
    pub fn new(id: u64, desc: &ColliderDesc) -> Result<Self, PhysicsError> {
        let worked = work_out(&desc.shape)?;
        Ok(Self {
            id,
            offset_m: desc.offset_m,
            turn: desc.rotation.normalize(),
            density_kg_m3: desc.density_kg_m3.max(0.0),
            skin: Skin {
                friction: desc.friction,
                restitution: desc.restitution,
                sensor: desc.sensor,
                is_mesh: worked.is_mesh,
            },
            worked,
        })
    }
}

fn positive(value: f32, what: &str) -> Result<f32, PhysicsError> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(PhysicsError::InvalidData(format!(
            "{what} must be positive, got {value}"
        )))
    }
}

/// Jolt's form of a shape.
pub fn work_out(shape: &Shape) -> Result<Worked, PhysicsError> {
    let solid = match shape {
        Shape::Sphere { radius_m } => oxijolt::Shape::new_sphere(positive(*radius_m, "a radius")?),
        Shape::Cuboid { half_extents_m } => {
            for along in half_extents_m.to_array() {
                positive(along, "a half extent")?;
            }
            oxijolt::Shape::new_box(jolt(*half_extents_m))
        }
        Shape::Capsule {
            half_height_m,
            radius_m,
        } => oxijolt::Shape::new_capsule(
            positive(*half_height_m, "a half height")?,
            positive(*radius_m, "a radius")?,
        ),
        Shape::TriangleMesh { vertices, indices } => return work_out_mesh(vertices, indices),
        Shape::Ready(ready) => {
            return ready.get::<Worked>().cloned().ok_or_else(|| {
                PhysicsError::InvalidData("another adapter worked this shape out".to_owned())
            });
        }
        Shape::HeightField { .. } => {
            return Err(PhysicsError::Unsupported("height fields".to_owned()));
        }
    };
    Ok(Worked {
        shape: Arc::new(solid.map_err(refused)?),
        is_mesh: false,
    })
}

fn work_out_mesh(vertices: &[[f32; 3]], indices: &[u32]) -> Result<Worked, PhysicsError> {
    let (triangles, rest) = indices.as_chunks::<3>();
    if triangles.is_empty() || !rest.is_empty() {
        return Err(PhysicsError::InvalidData(format!(
            "a triangle mesh needs three indices a triangle, got {}",
            indices.len()
        )));
    }
    let points: Vec<_> = vertices
        .iter()
        .map(|[x, y, z]| oxijolt::Vec3::new(*x, *y, *z))
        .collect();
    let (mesh, _) =
        oxijolt::Shape::new_mesh_with_settings(&points, triangles, &MeshSettings::default())
            .map_err(refused)?;
    Ok(Worked {
        shape: Arc::new(mesh),
        is_mesh: true,
    })
}

/// Works meshes out away from the world.
pub fn maker() -> ShapeMaker {
    Arc::new(|shape| match work_out(&shape) {
        Ok(worked) => Shape::Ready(ReadyShape::new(worked)),
        Err(_) => shape,
    })
}

/// How heavy a body is, where it balances in its own space and how hard it is to turn about
/// that point.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Weight {
    pub mass_kg: f32,
    pub center_m: Vec3,
    /// Row by row, about the body's own axes.
    pub inertia_kg_m2: [[f32; 3]; 3],
}

impl Weight {
    /// What the solid ones among `parts` come to, each with its own density. Meshes have no
    /// inside and weigh nothing.
    pub fn of(parts: &[Part]) -> Self {
        let weighed: Vec<_> = parts
            .iter()
            .filter(|part| !part.skin.sensor && part.density_kg_m3 > 0.0)
            .map(|part| {
                let of_water = part.worked.shape.mass_properties();
                let share = part.density_kg_m3 / JOLT_DENSITY_KG_M3;
                let at = part.offset_m + part.turn.rotate(vec3(part.worked.shape.center_of_mass()));
                (part, of_water.mass * share, share, at, of_water.inertia)
            })
            .collect();
        let mass_kg: f32 = weighed.iter().map(|(_, mass_kg, ..)| mass_kg).sum();
        if !(mass_kg > 0.0 && mass_kg.is_finite()) {
            return Self::default();
        }
        let mut center_m = Vec3::ZERO;
        for (_, part_kg, _, at, _) in &weighed {
            center_m += *at * (part_kg / mass_kg);
        }
        let mut inertia_kg_m2 = [[0.0; 3]; 3];
        for (part, part_kg, share, at, of_water) in &weighed {
            let arm = *at - center_m;
            let along = arm.to_array();
            let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| part.turn.rotate(axis).to_array());
            for (row, line) in inertia_kg_m2.iter_mut().enumerate() {
                for (column, sum) in line.iter_mut().enumerate() {
                    // Its own, turned with it.
                    for (i, from) in axes.iter().enumerate() {
                        for (j, to) in axes.iter().enumerate() {
                            *sum += from[row] * of_water[i][j] * share * to[column];
                        }
                    }
                    // And that of its distance from the balance point.
                    let straight = if row == column { arm.dot(arm) } else { 0.0 };
                    *sum += part_kg * (straight - along[row] * along[column]);
                }
            }
        }
        // Rounding may leave the two halves apart by a hair, and Jolt asks for them equal.
        for (row, column) in [(0, 1), (0, 2), (1, 2)] {
            let both = f32::midpoint(inertia_kg_m2[row][column], inertia_kg_m2[column][row]);
            inertia_kg_m2[row][column] = both;
            inertia_kg_m2[column][row] = both;
        }
        Self {
            mass_kg,
            center_m,
            inertia_kg_m2,
        }
    }

    /// Resistance to turning about each of the body's own axes.
    pub fn about_axes(&self) -> Vec3 {
        let [[x, ..], [_, y, _], [.., z]] = self.inertia_kg_m2;
        Vec3::new(x, y, z)
    }
}

/// All the colliders of a body as the one shape Jolt wants for it.
pub struct Form {
    pub shape: Arc<oxijolt::Shape>,
    /// The same with a child for each collider, in their order, when there is more than one.
    pub parts: Option<Arc<oxijolt::Shape>>,
}

impl Form {
    /// The form of `parts`, balanced at `center_m`. There has to be one at least.
    pub fn of(parts: &[Part], center_m: Vec3) -> Result<Self, PhysicsError> {
        let (shape, compound) = match parts {
            [only] if only.offset_m == Vec3::ZERO && only.turn == Quat::IDENTITY => {
                (only.worked.shape.clone(), None)
            }
            _ => {
                let children: Vec<_> = parts
                    .iter()
                    .map(|part| CompoundChild {
                        shape: &part.worked.shape,
                        position: jolt(part.offset_m),
                        rotation: jolt_turn(part.turn),
                        user_data: if part.skin.sensor { SENSOR } else { SOLID },
                    })
                    .collect();
                let compound = Arc::new(oxijolt::Shape::new_compound(&children).map_err(refused)?);
                let by_part = (parts.len() > 1).then(|| compound.clone());
                (compound, by_part)
            }
        };
        // Jolt balances it as if everything were as dense as water.
        let short_m = center_m - vec3(shape.center_of_mass());
        let has_mesh = parts.iter().any(|part| part.worked.is_mesh);
        let shape = if has_mesh || short_m.length() <= SAME_POINT_M {
            shape
        } else {
            Arc::new(
                oxijolt::Shape::new_offset_center_of_mass(&shape, jolt(short_m))
                    .map_err(refused)?,
            )
        };
        Ok(Self {
            shape,
            parts: compound,
        })
    }
}
