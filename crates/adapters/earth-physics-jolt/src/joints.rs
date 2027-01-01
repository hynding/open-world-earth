//! Joints as Jolt has them.

use crate::units::{jolt, place};
use ow_math::{Quat, Vec3};
use ow_port_physics::{JointDesc, JointKind};
use oxijolt::{ConstraintSpace, HingeConstraintSettings, SwingTwistConstraintSettings};
use std::f32::consts::PI;

/// The least a hinge may turn in all, in radians. Jolt wants a soft one below that.
const LEAST_TURN_RAD: f32 = 1.0e-3;

/// A joint for Jolt to make.
pub enum Joint {
    Ball(SwingTwistConstraintSettings),
    Hinge(HingeConstraintSettings),
}

/// The joint a description asks for, between bodies that balance at `first_center_m` and
/// `second_center_m` in their own space.
pub fn joint(desc: &JointDesc, first_center_m: Vec3, second_center_m: Vec3) -> Joint {
    let first = place((desc.first_anchor_m - first_center_m).as_dvec3());
    let second = place((desc.second_anchor_m - second_center_m).as_dvec3());
    match desc.kind {
        JointKind::Ball {
            axis,
            swing_rad,
            twist_rad,
        } => {
            let axis = axis.normalize_or(Vec3::X);
            let (along, across) = (jolt(axis), jolt(axis.any_orthonormal()));
            let (swing_rad, twist_rad) = (swing_rad.min(PI), twist_rad.min(PI));
            Joint::Ball(
                SwingTwistConstraintSettings::new(first, along, across)
                    .space(ConstraintSpace::LocalToBodyCom)
                    .frame1(first, along, across)
                    .frame2(second, along, across)
                    .half_cone_angles(swing_rad, swing_rad)
                    .twist_limits(-twist_rad, twist_rad),
            )
        }
        JointKind::Hinge {
            axis,
            least_rad,
            most_rad,
        } => {
            let axis = axis.normalize_or(Vec3::X);
            let across = axis.any_orthonormal();
            // Jolt's limits lie on either side of rest. Measured from the middle of what it
            // may turn, they always do.
            let middle_rad = f32::midpoint(least_rad, most_rad);
            let half_rad = ((most_rad - least_rad) / 2.0).clamp(LEAST_TURN_RAD, PI);
            let ahead = Quat::from_axis_angle(axis, middle_rad).rotate(across);
            Joint::Hinge(
                HingeConstraintSettings::new(first, jolt(axis), jolt(across))
                    .space(ConstraintSpace::LocalToBodyCom)
                    .frame1(first, jolt(axis), jolt(ahead))
                    .frame2(second, jolt(axis), jolt(across))
                    .limits(-half_rad, half_rad),
            )
        }
    }
}
