//! The port's numbers as Jolt's and back.

use ow_math::{DVec3, Quat, Vec3};
use ow_port_physics::PhysicsError;
use oxijolt::RVec3;
use oxijolt::limits::MAX_POSITION;

/// A direction or a size.
pub fn jolt(v: Vec3) -> oxijolt::Vec3 {
    oxijolt::Vec3::new(v.x, v.y, v.z)
}

/// A direction or a size from Jolt.
pub fn vec3(v: oxijolt::Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// A turn. Jolt takes only those of unit length.
pub fn jolt_turn(q: Quat) -> oxijolt::Quat {
    let [x, y, z, w] = q.normalize().to_array();
    oxijolt::Quat::from_xyzw(x, y, z, w)
}

/// A turn from Jolt.
pub fn quat(q: oxijolt::Quat) -> Quat {
    Quat::from_xyzw(q.x, q.y, q.z, q.w)
}

/// A place in the world.
pub fn place(v: DVec3) -> RVec3 {
    RVec3::new(v.x, v.y, v.z)
}

/// A place in the world from Jolt.
pub fn dvec3(v: RVec3) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

/// Whether Jolt takes a place: it is a number on every axis and no further out than Jolt
/// goes, which is past the far side of the Earth from its middle.
pub fn is_in_reach(v: DVec3) -> bool {
    [v.x, v.y, v.z]
        .iter()
        .all(|along| along.abs() <= MAX_POSITION)
}

/// A vector no longer than `most`, in the same direction.
pub fn at_most(v: Vec3, most: f32) -> Vec3 {
    let length = v.length();
    if length <= most {
        return v;
    }
    // Shortened by a little more, or rounding could leave it too long.
    v * (most * 0.999_99 / length)
}

/// What Jolt refused, in the port's words.
pub fn refused(why: impl std::fmt::Display) -> PhysicsError {
    PhysicsError::InvalidData(why.to_string())
}
