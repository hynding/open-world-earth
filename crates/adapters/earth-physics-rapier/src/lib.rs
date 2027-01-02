//! The physics port implemented with Rapier.
//!
//! [`RapierPhysics`] keeps a Rapier world in 32-bit numbers measured from a
//! movable origin, so it stays accurate millions of metres from the world's
//! zero, where the Earth's surface is. No Rapier type appears in this crate's
//! interface.

use ow_math::{DVec3, Quat, Transform, Vec3};
use ow_port_physics::{
    BodyDesc, BodyId, BodyKind, BodyState, ColliderDesc, ColliderId, ContactEvent, JointDesc,
    JointId, JointKind, MassProperties, PhysicsCapabilities, PhysicsError, PhysicsPort, RayHit,
    ReadyShape, Shape, ShapeHit, ShapeMaker, ShapePacker, Surfaces,
};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::parry::shape::TriMesh;
use rapier3d::prelude::{
    ActiveEvents, ColliderBuilder, ColliderHandle, ColliderSet, CollisionEvent, ContactPair,
    EventHandler, GenericJoint, GenericJointBuilder, ImpulseJointHandle, JointAxesMask, JointAxis,
    PhysicsWorld, Pose, QueryFilter, Ray, Real, RigidBodyBuilder, RigidBodyHandle, RigidBodySet,
    Rotation, SharedShape, SoftBodySet, SoftBodyTearEvent, TriMeshFlags, Vector,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// The longest step taken at once, in seconds. A longer one is cut to this,
/// so a stalled frame cannot throw bodies through the ground.
const MAX_STEP_SECONDS: f32 = 0.1;

fn vector(v: Vec3) -> Vector {
    Vector::new(v.x, v.y, v.z)
}

fn vec3(v: Vector) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn rotation(q: Quat) -> Rotation {
    let [x, y, z, w] = q.normalize().to_array();
    Rotation::from_xyzw(x, y, z, w)
}

fn quat(r: Rotation) -> Quat {
    Quat::from_xyzw(r.x, r.y, r.z, r.w)
}

/// The least angle of a cone that is only limited outward: below any angle
/// the cone measures, so that the limit never holds the joint at rest.
const NO_LEAST_RAD: f32 = -1.0;

/// Rapier's own form of a joint: its first angular axis is the port's axis.
fn joint_data(desc: &JointDesc) -> GenericJoint {
    let points = JointAxesMask::LIN_AXES;
    let (axis, locked) = match desc.kind {
        JointKind::Ball { axis, .. } => (axis, points),
        JointKind::Hinge { axis, .. } => {
            (axis, points | JointAxesMask::ANG_Y | JointAxesMask::ANG_Z)
        }
    };
    let turn = GenericJoint::complete_ang_frame(vector(axis.normalize_or(Vec3::X)));
    let joint = GenericJointBuilder::new(locked)
        .local_frame1(Pose::from_parts(vector(desc.first_anchor_m), turn))
        .local_frame2(Pose::from_parts(vector(desc.second_anchor_m), turn))
        .contacts_enabled(false);
    match desc.kind {
        // The two other axes together make a cone about the first.
        JointKind::Ball {
            swing_rad,
            twist_rad,
            ..
        } => joint
            .coupled_axes(JointAxesMask::ANG_Y | JointAxesMask::ANG_Z)
            .limits(JointAxis::AngX, [-twist_rad, twist_rad])
            .limits(JointAxis::AngY, [NO_LEAST_RAD, swing_rad]),
        JointKind::Hinge {
            least_rad,
            most_rad,
            ..
        } => joint.limits(JointAxis::AngX, [least_rad, most_rad]),
    }
    .build()
}

/// Collects the pairs of colliders that began touching during a step.
#[derive(Default)]
struct Started(Mutex<Vec<(ColliderHandle, ColliderHandle)>>);

impl EventHandler for Started {
    fn handle_collision_event(
        &self,
        _bodies: &RigidBodySet,
        _colliders: &ColliderSet,
        event: CollisionEvent,
        _contact_pair: Option<&ContactPair>,
    ) {
        if let CollisionEvent::Started(first, second, _) = event
            && let Ok(mut pairs) = self.0.lock()
        {
            pairs.push((first, second));
        }
    }

    fn handle_contact_force_event(
        &self,
        _dt: Real,
        _bodies: &RigidBodySet,
        _colliders: &ColliderSet,
        _contact_pair: &ContactPair,
        _total_force_magnitude: Real,
    ) {
    }

    fn handle_soft_body_tear_event(&self, _soft_bodies: &SoftBodySet, _event: &SoftBodyTearEvent) {}
}

/// The friction and the restitution a collider was made with, as the number Rapier keeps with
/// it.
fn as_made(friction: f32, restitution: f32) -> u128 {
    u128::from(friction.to_bits()) | u128::from(restitution.to_bits()) << 32
}

/// The friction and the restitution in what [`as_made`] made.
fn made_with(user_data: u128) -> (f32, f32) {
    let bits = |from: u32| f32::from_bits((user_data >> from) as u32);
    (bits(0), bits(32))
}

/// A physics world simulated by Rapier.
pub struct RapierPhysics {
    world: PhysicsWorld,
    /// World metres of the point Rapier's own zero stands for.
    origin: DVec3,
    bodies: BTreeMap<u64, RigidBodyHandle>,
    colliders: BTreeMap<u64, ColliderHandle>,
    joints: BTreeMap<u64, ImpulseJointHandle>,
    surfaces: Surfaces,
    next_id: u64,
    /// Bodies given a force or a turning force since the last step.
    pushed: BTreeSet<u64>,
    started: Started,
    contacts: Vec<ContactEvent>,
}

impl Default for RapierPhysics {
    fn default() -> Self {
        Self::new()
    }
}

impl RapierPhysics {
    /// An empty world with gravity of 9.81 metres per second squared along
    /// -Y and its origin at the world's zero.
    pub fn new() -> Self {
        Self {
            world: PhysicsWorld::new(),
            origin: DVec3::ZERO,
            bodies: BTreeMap::new(),
            colliders: BTreeMap::new(),
            surfaces: Surfaces::default(),
            joints: BTreeMap::new(),
            next_id: 1,
            pushed: BTreeSet::new(),
            started: Started::default(),
            contacts: Vec::new(),
        }
    }

    fn handle(&self, body: BodyId) -> Result<RigidBodyHandle, PhysicsError> {
        self.bodies
            .get(&body.0)
            .copied()
            .ok_or(PhysicsError::UnknownBody(body))
    }

    fn body_mut(
        &mut self,
        body: BodyId,
    ) -> Result<&mut rapier3d::prelude::RigidBody, PhysicsError> {
        let handle = self.handle(body)?;
        self.world
            .bodies
            .get_mut(handle)
            .ok_or(PhysicsError::UnknownBody(body))
    }

    /// World metres as Rapier's own, measured from the origin.
    fn local(&self, world: DVec3) -> Vector {
        vector((world - self.origin).as_vec3())
    }

    fn world_m(&self, local: Vector) -> DVec3 {
        self.origin + vec3(local).as_dvec3()
    }

    fn pose(&self, transform: &Transform) -> Pose {
        Pose::from_parts(
            self.local(transform.translation),
            rotation(transform.rotation),
        )
    }

    /// The body a collider belongs to, by the identifier the port gave it.
    fn owner(&self, collider: ColliderHandle) -> Option<BodyId> {
        let parent = self.world.colliders.get(collider)?.parent()?;
        let body = self.world.bodies.get(parent)?;
        u64::try_from(body.user_data).ok().map(BodyId)
    }

    fn filter(&self, ignore: Option<BodyId>) -> QueryFilter<'_> {
        let filter = QueryFilter::default().exclude_sensors();
        match ignore.and_then(|body| self.bodies.get(&body.0)) {
            Some(handle) => filter.exclude_rigid_body(*handle),
            None => filter,
        }
    }

    fn shape(shape: &Shape) -> Result<SharedShape, PhysicsError> {
        let positive = |value: f32, what: &str| {
            if value.is_finite() && value > 0.0 {
                Ok(value)
            } else {
                Err(PhysicsError::InvalidData(format!(
                    "{what} must be positive, got {value}"
                )))
            }
        };
        match shape {
            Shape::Sphere { radius_m } => Ok(SharedShape::ball(positive(*radius_m, "a radius")?)),
            Shape::Cuboid { half_extents_m } => Ok(SharedShape::cuboid(
                positive(half_extents_m.x, "a half extent")?,
                positive(half_extents_m.y, "a half extent")?,
                positive(half_extents_m.z, "a half extent")?,
            )),
            Shape::Capsule {
                half_height_m,
                radius_m,
            } => Ok(SharedShape::capsule_y(
                positive(*half_height_m, "a half height")?,
                positive(*radius_m, "a radius")?,
            )),
            Shape::TriangleMesh { vertices, indices } => {
                if indices.len() % 3 != 0 || indices.is_empty() {
                    return Err(PhysicsError::InvalidData(format!(
                        "a triangle mesh needs three indices a triangle, got {}",
                        indices.len()
                    )));
                }
                if indices
                    .iter()
                    .any(|index| *index as usize >= vertices.len())
                {
                    return Err(PhysicsError::InvalidData(
                        "a triangle mesh index points past the last vertex".to_owned(),
                    ));
                }
                if vertices.iter().flatten().any(|value| !value.is_finite()) {
                    return Err(PhysicsError::InvalidData(
                        "a triangle mesh vertex is not a finite number".to_owned(),
                    ));
                }
                let points = vertices
                    .iter()
                    .map(|[x, y, z]| Vector::new(*x, *y, *z))
                    .collect();
                let triangles = indices.as_chunks::<3>().0.to_vec();
                // Without this a wheel or a ball rolling over the seam
                // between two flat triangles can catch on it.
                SharedShape::trimesh_with_flags(points, triangles, TriMeshFlags::FIX_INTERNAL_EDGES)
                    .map_err(|error| PhysicsError::InvalidData(error.to_string()))
            }
            Shape::Ready(ready) => ready.get::<SharedShape>().cloned().ok_or_else(|| {
                PhysicsError::InvalidData("another adapter worked this shape out".to_owned())
            }),
            Shape::HeightField { .. } => Err(PhysicsError::Unsupported("height fields".to_owned())),
        }
    }
}

/// How a mesh that was worked out is sent to another copy of this program. Nothing else takes
/// long enough to be worth it.
fn packer() -> ShapePacker {
    ShapePacker {
        pack: |shape| {
            let Shape::Ready(ready) = shape else {
                return None;
            };
            let mesh = ready.get::<SharedShape>()?.as_trimesh()?;
            postcard::to_allocvec(mesh).ok()
        },
        unpack: |bytes| {
            let read: TriMesh = postcard::from_bytes(bytes).ok()?;
            // What is read grows by doubling, and a mesh is kept for as long as its tile is. A
            // copy takes no more room than it needs, which on a busy street is a third less.
            let mesh = read.clone();
            Some(Shape::Ready(ReadyShape::new(SharedShape::new(mesh))))
        },
    }
}

/// Works meshes out without a world, and sends them: for a copy of this program that helps
/// another one.
pub fn shapes_to_send() -> (ShapeMaker, ShapePacker) {
    (maker(), packer())
}

fn maker() -> ShapeMaker {
    Arc::new(|shape| match RapierPhysics::shape(&shape) {
        Ok(ready) => Shape::Ready(ReadyShape::new(ready)),
        Err(_) => shape,
    })
}

impl PhysicsPort for RapierPhysics {
    fn capabilities(&self) -> PhysicsCapabilities {
        PhysicsCapabilities {
            adapter_name: "rapier".to_owned(),
            collisions: true,
            continuous_collision: true,
            // That needs Rapier's enhanced-determinism build, which gives
            // up the fast paths; phase 6 decides whether to pay for it.
            cross_platform_deterministic: false,
            triangle_meshes: true,
            height_fields: false,
            shape_casts: true,
            joints: true,
        }
    }

    fn set_gravity(&mut self, gravity: Vec3) {
        if gravity.is_finite() {
            self.world.gravity = vector(gravity);
        }
    }

    fn set_surfaces(&mut self, surfaces: Surfaces) {
        let Some(surfaces) = surfaces.usable().filter(|new| *new != self.surfaces) else {
            return;
        };
        self.surfaces = surfaces;
        for (_, collider) in self.world.colliders.iter_mut() {
            let (friction, restitution) = made_with(collider.user_data);
            collider.set_friction(surfaces.friction(friction));
            collider.set_restitution(surfaces.restitution(restitution));
        }
    }

    fn create_body(&mut self, desc: BodyDesc) -> Result<BodyId, PhysicsError> {
        desc.check()?;
        let id = self.next_id;
        self.next_id += 1;
        let builder = match desc.kind {
            BodyKind::Static => RigidBodyBuilder::fixed(),
            BodyKind::Dynamic => RigidBodyBuilder::dynamic(),
            BodyKind::Kinematic => RigidBodyBuilder::kinematic_velocity_based(),
        };
        let mut builder = builder
            .pose(self.pose(&desc.transform))
            .linvel(vector(desc.linear_velocity))
            .angvel(vector(desc.angular_velocity))
            .linear_damping(desc.linear_damping.max(0.0))
            .angular_damping(desc.angular_damping.max(0.0))
            .gravity_scale(desc.gravity_scale)
            .ccd_enabled(desc.continuous_collision)
            .user_data(u128::from(id));
        if desc.lock_rotation {
            builder = builder.lock_rotations();
        }
        let handle = self.world.insert_body(builder);
        self.bodies.insert(id, handle);
        Ok(BodyId(id))
    }

    fn remove_body(&mut self, body: BodyId) -> Result<(), PhysicsError> {
        let handle = self.handle(body)?;
        self.bodies.remove(&body.0);
        self.pushed.remove(&body.0);
        let world = &self.world;
        self.colliders.retain(|_, collider| {
            world.colliders.get(*collider).and_then(|c| c.parent()) != Some(handle)
        });
        self.world.remove_body(handle);
        // Its joints went with it.
        let world = &self.world;
        self.joints
            .retain(|_, joint| world.impulse_joints.get(*joint).is_some());
        Ok(())
    }

    fn shape_maker(&self) -> ShapeMaker {
        maker()
    }

    fn shape_packer(&self) -> Option<ShapePacker> {
        Some(packer())
    }

    fn add_collider(
        &mut self,
        body: BodyId,
        collider: ColliderDesc,
    ) -> Result<ColliderId, PhysicsError> {
        let handle = self.handle(body)?;
        collider.check()?;
        let shape = Self::shape(&collider.shape)?;
        // The ground and what stands on it never move, and to weigh a mesh of many
        // triangles takes longer than a frame.
        let is_fixed = self.world.bodies.get(handle).is_some_and(|b| b.is_fixed());
        let density_kg_m3 = if is_fixed && shape.as_trimesh().is_some() {
            0.0
        } else {
            collider.density_kg_m3.max(0.0)
        };
        let built = ColliderBuilder::new(shape)
            .position(Pose::from_parts(
                vector(collider.offset_m),
                rotation(collider.rotation),
            ))
            .density(density_kg_m3)
            .friction(self.surfaces.friction(collider.friction))
            .restitution(self.surfaces.restitution(collider.restitution))
            .user_data(as_made(collider.friction, collider.restitution))
            .sensor(collider.sensor)
            .active_events(ActiveEvents::COLLISION_EVENTS);
        let added = self.world.insert_collider(built, Some(handle));
        // Rapier works the mass out at the next step; the port promises it
        // as soon as the collider is on.
        let PhysicsWorld {
            bodies, colliders, ..
        } = &mut self.world;
        if let Some(owner) = bodies.get_mut(handle) {
            owner.recompute_mass_properties_from_colliders(colliders);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.colliders.insert(id, added);
        Ok(ColliderId(id))
    }

    fn remove_collider(&mut self, collider: ColliderId) -> Result<(), PhysicsError> {
        let handle = self
            .colliders
            .remove(&collider.0)
            .ok_or(PhysicsError::UnknownCollider(collider))?;
        let parent = self.world.colliders.get(handle).and_then(|c| c.parent());
        self.world.remove_collider(handle);
        let PhysicsWorld {
            bodies, colliders, ..
        } = &mut self.world;
        if let Some(owner) = parent.and_then(|parent| bodies.get_mut(parent)) {
            owner.recompute_mass_properties_from_colliders(colliders);
        }
        Ok(())
    }

    fn create_joint(&mut self, desc: JointDesc) -> Result<JointId, PhysicsError> {
        if let Some(problem) = desc.problem() {
            return Err(PhysicsError::InvalidData(problem.to_owned()));
        }
        let (first, second) = (self.handle(desc.first)?, self.handle(desc.second)?);
        let handle = self
            .world
            .insert_impulse_joint(first, second, joint_data(&desc));
        let id = self.next_id;
        self.next_id += 1;
        self.joints.insert(id, handle);
        Ok(JointId(id))
    }

    fn remove_joint(&mut self, joint: JointId) -> Result<(), PhysicsError> {
        let handle = self
            .joints
            .remove(&joint.0)
            .ok_or(PhysicsError::UnknownJoint(joint))?;
        self.world.remove_impulse_joint(handle);
        Ok(())
    }

    fn body_state(&self, body: BodyId) -> Result<BodyState, PhysicsError> {
        let handle = self.handle(body)?;
        let held = self
            .world
            .bodies
            .get(handle)
            .ok_or(PhysicsError::UnknownBody(body))?;
        Ok(BodyState {
            transform: Transform::from_translation(self.world_m(held.translation()))
                .with_rotation(quat(*held.rotation())),
            linear_velocity: vec3(held.linvel()),
            angular_velocity: vec3(held.angvel()),
            sleeping: held.is_sleeping(),
        })
    }

    fn set_body_transform(
        &mut self,
        body: BodyId,
        transform: Transform,
    ) -> Result<(), PhysicsError> {
        let pose = self.pose(&transform);
        if !pose.is_finite() {
            return Err(PhysicsError::InvalidData(
                "a transform holds a number that is not finite".to_owned(),
            ));
        }
        self.body_mut(body)?.set_position(pose, true);
        Ok(())
    }

    fn set_body_velocity(
        &mut self,
        body: BodyId,
        linear: Vec3,
        angular: Vec3,
    ) -> Result<(), PhysicsError> {
        let held = self.body_mut(body)?;
        if !linear.is_finite() || !angular.is_finite() {
            return Err(PhysicsError::InvalidData(
                "a velocity is not a finite number".to_owned(),
            ));
        }
        held.set_linvel(vector(linear), true);
        held.set_angvel(vector(angular), true);
        Ok(())
    }

    fn apply_force(&mut self, body: BodyId, force: Vec3) -> Result<(), PhysicsError> {
        let held = self.body_mut(body)?;
        if force.is_finite() {
            held.add_force(vector(force), true);
            self.pushed.insert(body.0);
        }
        Ok(())
    }

    fn apply_force_at_point(
        &mut self,
        body: BodyId,
        force: Vec3,
        point: DVec3,
    ) -> Result<(), PhysicsError> {
        let at = self.local(point);
        let held = self.body_mut(body)?;
        if force.is_finite() && at.is_finite() {
            held.add_force_at_point(vector(force), at, true);
            self.pushed.insert(body.0);
        }
        Ok(())
    }

    fn apply_impulse(&mut self, body: BodyId, impulse: Vec3) -> Result<(), PhysicsError> {
        let held = self.body_mut(body)?;
        if impulse.is_finite() {
            held.apply_impulse(vector(impulse), true);
        }
        Ok(())
    }

    fn apply_torque(&mut self, body: BodyId, torque: Vec3) -> Result<(), PhysicsError> {
        let held = self.body_mut(body)?;
        if torque.is_finite() {
            held.add_torque(vector(torque), true);
            self.pushed.insert(body.0);
        }
        Ok(())
    }

    fn body_mass(&self, body: BodyId) -> Result<MassProperties, PhysicsError> {
        let handle = self.handle(body)?;
        let held = self
            .world
            .bodies
            .get(handle)
            .ok_or(PhysicsError::UnknownBody(body))?;
        let local = &held.mass_properties().local_mprops;
        Ok(MassProperties {
            mass_kg: local.mass(),
            center_of_mass: self.world_m(local.world_com(held.position())),
            // About the body's principal axes, which for the symmetric
            // bodies the core builds are its own axes.
            inertia_kg_m2: vec3(local.principal_inertia()),
        })
    }

    fn step(&mut self, dt_seconds: f32) {
        if !dt_seconds.is_finite() || dt_seconds <= 0.0 {
            return;
        }
        self.world.integration_parameters.dt = dt_seconds.min(MAX_STEP_SECONDS);
        self.world.step_with_events(&(), &self.started);
        // A force lasts one step.
        for id in std::mem::take(&mut self.pushed) {
            if let Some(held) = self
                .bodies
                .get(&id)
                .and_then(|handle| self.world.bodies.get_mut(*handle))
            {
                held.reset_forces(false);
                held.reset_torques(false);
            }
        }
        let pairs = match self.started.0.lock() {
            Ok(mut pairs) => std::mem::take(&mut *pairs),
            Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()),
        };
        for (first, second) in pairs {
            let (Some(first_body), Some(second_body)) = (self.owner(first), self.owner(second))
            else {
                continue;
            };
            let impulse_ns = self
                .world
                .narrow_phase
                .contact_pair(first, second)
                .map_or(0.0, |pair| pair.total_impulse().length());
            self.contacts.push(ContactEvent {
                first: first_body,
                second: second_body,
                impulse_ns,
            });
        }
    }

    fn drain_contacts(&mut self) -> Vec<ContactEvent> {
        std::mem::take(&mut self.contacts)
    }

    fn raycast(
        &self,
        origin: DVec3,
        direction: Vec3,
        max_distance_m: f64,
        ignore: Option<BodyId>,
    ) -> Option<RayHit> {
        let length = direction.length();
        if !length.is_finite() || length <= f32::EPSILON || !max_distance_m.is_finite() {
            return None;
        }
        let unit = direction / length;
        let ray = Ray::new(self.local(origin), vector(unit));
        if !ray.origin.is_finite() {
            return None;
        }
        let (collider, hit) = self.world.cast_ray_and_get_normal(
            &ray,
            max_distance_m.max(0.0) as f32,
            true,
            self.filter(ignore),
        )?;
        let distance_m = f64::from(hit.time_of_impact);
        Some(RayHit {
            body: self.owner(collider)?,
            distance_m,
            point: origin + unit.as_dvec3() * distance_m,
            normal: vec3(hit.normal),
        })
    }

    fn cast_shape(
        &self,
        shape: &Shape,
        from: Transform,
        direction: Vec3,
        max_distance_m: f64,
        ignore: Option<BodyId>,
    ) -> Option<ShapeHit> {
        let length = direction.length();
        if !length.is_finite() || length <= f32::EPSILON || !max_distance_m.is_finite() {
            return None;
        }
        let swept = match shape {
            // Only solid shapes with a middle can be swept.
            Shape::TriangleMesh { .. } | Shape::HeightField { .. } | Shape::Ready(_) => {
                return None;
            }
            _ => Self::shape(shape).ok()?,
        };
        let pose = self.pose(&from);
        if !pose.is_finite() {
            return None;
        }
        let options = ShapeCastOptions {
            max_time_of_impact: max_distance_m.max(0.0) as f32,
            target_distance: 0.0,
            // A shape already touching something may still move away from it.
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        let (collider, hit) = self.world.cast_shape(
            &pose,
            vector(direction / length),
            swept.as_ref(),
            options,
            self.filter(ignore),
        )?;
        Some(ShapeHit {
            body: self.owner(collider)?,
            distance_m: f64::from(hit.time_of_impact),
            normal: vec3(hit.normal1),
        })
    }

    fn set_origin(&mut self, origin: DVec3) {
        if !(origin.x.is_finite() && origin.y.is_finite() && origin.z.is_finite()) {
            return;
        }
        let shift = vector((self.origin - origin).as_vec3());
        self.origin = origin;
        if shift == Vector::ZERO || self.bodies.is_empty() {
            return;
        }
        for handle in self.bodies.values() {
            if let Some(held) = self.world.bodies.get_mut(*handle) {
                let sleeping = held.is_sleeping();
                held.set_translation(held.translation() + shift, !sleeping);
            }
        }
        // Rays and sweeps asked before the next step must see the move.
        self.world.detect_collisions(&(), &());
    }

    fn body_count(&self) -> usize {
        self.bodies.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_conformance::check_physics;

    // Every check of play, as one test each: they are written once for all engines in the core.
    ow_runtime::play_checks!(Box::new(RapierPhysics::new()));

    #[test]
    fn rapier_passes_the_physics_conformance_checks() {
        let mut physics = RapierPhysics::new();
        check_physics(&mut physics).into_result().unwrap();
    }
}
