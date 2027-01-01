//! The physics port implemented with Jolt Physics.
//!
//! [`JoltPhysics`] is the third physics adapter. Jolt is written in C++ and reached through
//! the safe interface of `oxijolt`, which builds it from source. No type of either appears in
//! this crate's interface.
//!
//! Jolt is built to keep places in 64 bits, so bodies are where the world says and the
//! movable origin of the port has nothing to do.
//!
//! Jolt gives a body one shape for good and its mass with it, where the port puts colliders
//! on one by one. So a body is handed to Jolt when it is first needed: at the next step, or
//! when something pushes it. Until then, and for as long as it has no collider, the adapter
//! keeps it itself.

mod joints;
mod shapes;
mod touch;
mod units;

#[cfg(test)]
mod tests;

use crate::joints::{Joint, joint};
use crate::shapes::{Form, Part, SOLID_ONLY, Weight, maker, work_out};
use crate::touch::{Started, Touch};
use crate::units::{at_most, dvec3, is_in_reach, jolt, jolt_turn, place, quat, refused, vec3};
use ow_math::{DVec3, Transform, Vec3};
use ow_port_physics::{
    BodyDesc, BodyId, BodyKind, BodyState, ColliderDesc, ColliderId, ContactEvent, JointDesc,
    JointId, MassProperties, PhysicsCapabilities, PhysicsError, PhysicsPort, RayHit, Shape,
    ShapeHit, ShapeMaker, Surfaces,
};
use oxijolt::limits::{
    MAX_ANGULAR_VELOCITY, MAX_GRAVITY_FACTOR, MAX_LINEAR_VELOCITY, MAX_VELOCITY_CHANGE,
};
use oxijolt::{
    Activation, AllowedDofs, AnyConstraintId, BodySettings, BroadPhaseLayer, CollisionLayers,
    EventSettings, Inertia, MotionQuality, ObjectLayer, PhysicsWorld, QueryFilter, RayCast,
    ShapeCast, WorldSettings,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The longest step taken at once, in seconds. A longer one is cut to this, so a stalled
/// frame cannot throw bodies through the ground.
const MAX_STEP_SECONDS: f32 = 0.1;
/// The longest Jolt goes on between two looks at what collides, in seconds. Its makers
/// advise against more.
const MOST_BETWEEN_LOOKS_S: f32 = 1.0 / 50.0;
/// The most bodies there can be.
const MOST_BODIES: u32 = 1 << 16;
/// The most pairs of bodies near each other, and places where two touch, in one step.
const MOST_PAIRS: u32 = 1 << 16;
const MOST_CONTACTS: u32 = 1 << 15;
/// What a step may write down while it runs, in bytes.
const STEP_MEMORY_BYTES: u32 = 64 << 20;
/// How far things may be into each other before Jolt parts them, in metres. Its own 2 cm is as
/// much as people keep from what they walk against, who would then push nothing out of their
/// way; with much less a tall stack leans.
const SINKS_IN_M: f32 = 0.006;
/// The furthest a ray or a sweep looks, in metres.
const FURTHEST_M: f64 = 1.0e6;
/// A sweep that begins touching something goes on if it moves along it or away from it: if
/// the share of its way that leads into the thing is less than this.
const INTO_SHARE: f32 = 1.0e-3;

/// Which of Jolt's layers a body is in.
#[derive(Clone, Copy)]
struct Layers {
    still: ObjectLayer,
    moving: ObjectLayer,
    /// For bodies nothing stops at.
    sensing: ObjectLayer,
}

fn layers() -> (CollisionLayers, Layers) {
    let (ground, air) = (BroadPhaseLayer::new(0), BroadPhaseLayer::new(1));
    let mut setup = CollisionLayers::new(2);
    let layers = Layers {
        still: setup.add_object_layer(ground),
        moving: setup.add_object_layer(air),
        sensing: setup.add_object_layer(air),
    };
    setup
        .enable_collision(layers.still, layers.moving)
        .enable_collision(layers.moving, layers.moving)
        .enable_collision(layers.sensing, layers.moving);
    (setup, layers)
}

/// One body the adapter was given.
struct Body {
    /// How it was made.
    desc: BodyDesc,
    parts: Vec<Part>,
    weight: Weight,
    /// Jolt's own, once it has it.
    held: Option<oxijolt::BodyId>,
    /// Where it is while Jolt does not have it.
    state: BodyState,
}

impl Body {
    /// Whether forces move it. A body that weighs nothing cannot be pushed.
    fn is_pushed(&self) -> bool {
        self.desc.kind == BodyKind::Dynamic && self.weight.mass_kg > 0.0
    }

    fn settings(&self, id: u64, state: &BodyState, layers: Layers) -> BodySettings {
        let senses_only = self.parts.iter().all(|part| part.skin.sensor);
        let settings = match self.desc.kind {
            BodyKind::Static => BodySettings::new_static(),
            BodyKind::Dynamic if self.weight.mass_kg > 0.0 => BodySettings::new_dynamic(),
            BodyKind::Dynamic | BodyKind::Kinematic => BodySettings::new_kinematic(),
        };
        let layer = if senses_only {
            layers.sensing
        } else if self.desc.kind == BodyKind::Static {
            layers.still
        } else {
            layers.moving
        };
        let settings = settings
            .position(place(state.transform.translation))
            .rotation(jolt_turn(state.transform.rotation))
            .object_layer(layer)
            .sensor(senses_only)
            .user_data(id);
        if self.desc.kind == BodyKind::Static {
            return settings;
        }
        let (mass_kg, inertia) = if self.weight.mass_kg > 0.0 {
            (
                self.weight.mass_kg,
                Inertia::Tensor(self.weight.inertia_kg_m2),
            )
        } else {
            // Jolt asks every body that moves for a mass, and uses it for none that is not
            // pushed.
            (1.0, Inertia::Principal(oxijolt::Vec3::new(1.0, 1.0, 1.0)))
        };
        let settings = settings
            .linear_velocity(jolt(at_most(state.linear_velocity, MAX_LINEAR_VELOCITY)))
            .angular_velocity(jolt(at_most(state.angular_velocity, MAX_ANGULAR_VELOCITY)))
            .linear_damping(self.desc.linear_damping.max(0.0))
            .angular_damping(self.desc.angular_damping.max(0.0))
            .gravity_factor(
                self.desc
                    .gravity_scale
                    .clamp(-MAX_GRAVITY_FACTOR, MAX_GRAVITY_FACTOR),
            )
            .mass_and_inertia(mass_kg, inertia)
            // Without this a wheel or a ball rolling over the seam between two flat
            // triangles can catch on it.
            .enhanced_internal_edge_removal(self.is_pushed());
        let settings = if self.desc.lock_rotation && self.is_pushed() {
            settings.allowed_dofs(
                AllowedDofs::TRANSLATION_X
                    | AllowedDofs::TRANSLATION_Y
                    | AllowedDofs::TRANSLATION_Z,
            )
        } else {
            settings
        };
        if self.desc.continuous_collision && self.is_pushed() {
            settings.motion_quality(MotionQuality::LinearCast)
        } else {
            settings
        }
    }
}

/// One joint the adapter was given.
struct Joined {
    desc: JointDesc,
    held: AnyConstraintId,
}

/// A physics world simulated by Jolt.
pub struct JoltPhysics {
    world: PhysicsWorld,
    layers: Layers,
    bodies: BTreeMap<u64, Body>,
    /// The body each collider is on.
    colliders: BTreeMap<u64, u64>,
    joints: BTreeMap<u64, Joined>,
    /// The bodies whose colliders are others than Jolt knows.
    stale: BTreeSet<u64>,
    /// The bodies without colliders, which move without Jolt.
    bare: BTreeSet<u64>,
    /// How many colliders are sensors. Queries are quicker while there are none.
    sensors: usize,
    next_id: u64,
    touch: Arc<Touch>,
    started: Started,
    contacts: Vec<ContactEvent>,
}

impl JoltPhysics {
    /// An empty world with gravity of 9.81 metres per second squared along -Y.
    ///
    /// # Errors
    /// When there is no memory for it.
    pub fn new() -> Result<Self, PhysicsError> {
        let (setup, layers) = layers();
        let settings = WorldSettings::default()
            .layers(setup)
            .max_bodies(MOST_BODIES)
            .max_body_pairs(MOST_PAIRS)
            .max_contact_constraints(MOST_CONTACTS)
            .temp_allocator_size(STEP_MEMORY_BYTES)
            .penetration_slop(SINKS_IN_M)
            .single_threaded();
        let mut world = PhysicsWorld::new(settings).map_err(refused)?;
        let touch = Arc::new(Touch::default());
        world.set_event_settings(EventSettings::default().collision_estimates(true));
        world.set_contact_listener(Some(touch.clone()));
        Ok(Self {
            world,
            layers,
            bodies: BTreeMap::new(),
            colliders: BTreeMap::new(),
            joints: BTreeMap::new(),
            stale: BTreeSet::new(),
            bare: BTreeSet::new(),
            sensors: 0,
            next_id: 1,
            touch,
            started: Started::default(),
            contacts: Vec::new(),
        })
    }

    fn allocate(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn body(&self, body: BodyId) -> Result<&Body, PhysicsError> {
        self.bodies
            .get(&body.0)
            .ok_or(PhysicsError::UnknownBody(body))
    }

    /// Where a body is and how it moves, from whoever has it.
    fn state_of(&self, body: &Body) -> BodyState {
        let Some(held) = body.held.and_then(|held| self.world.body(held).ok()) else {
            return body.state;
        };
        BodyState {
            transform: Transform::from_translation(dvec3(held.position()))
                .with_rotation(quat(held.rotation())),
            linear_velocity: vec3(held.linear_velocity()),
            angular_velocity: vec3(held.angular_velocity()),
            sleeping: held.is_sleeping(),
        }
    }

    /// Takes a body back from Jolt, with its joints.
    fn take_back(&mut self, id: u64) {
        let Some(body) = self.bodies.get(&id) else {
            return;
        };
        let (state, held) = (self.state_of(body), body.held);
        if let Some(held) = held {
            for joined in self.joints.values() {
                if [joined.desc.first.0, joined.desc.second.0].contains(&id) {
                    // One that went with the body at its other end is not there any more.
                    let _ = self.world.remove_constraint(joined.held);
                }
            }
            let _ = self.world.remove_body(held);
            self.touch.undress(held);
            self.started.disown(held);
        }
        if let Some(body) = self.bodies.get_mut(&id) {
            body.state = state;
            body.held = None;
        }
    }

    /// Hands a body to Jolt as its colliders are now.
    fn hand_over(&mut self, id: u64) -> Result<(), PhysicsError> {
        let Some(body) = self.bodies.get(&id) else {
            return Ok(());
        };
        if body.parts.is_empty() {
            self.take_back(id);
            return Ok(());
        }
        let form = Form::of(&body.parts, body.weight.center_m)?;
        // What stands still has no mass to change, and who leans on it stays as they are.
        if body.desc.kind == BodyKind::Static
            && let Some(held) = body.held
            && let Ok(mut standing) = self.world.body_mut(held)
            && !standing.is_sensor()
            && !body.parts.iter().all(|part| part.skin.sensor)
        {
            standing
                .set_shape(&form.shape, None, Activation::DontActivate)
                .map_err(refused)?;
            self.touch.dress(held, &form, &body.parts);
            return Ok(());
        }
        self.take_back(id);
        let Some(body) = self.bodies.get_mut(&id) else {
            return Ok(());
        };
        let settings = body.settings(id, &body.state, self.layers);
        let held = self
            .world
            .create_body(&form.shape, &settings)
            .map_err(refused)?;
        body.held = Some(held);
        self.started.own(held, id);
        self.touch.dress(held, &form, &body.parts);
        // Its joints went when Jolt gave it back.
        let broken: Vec<u64> = self
            .joints
            .iter()
            .filter(|(_, joined)| [joined.desc.first.0, joined.desc.second.0].contains(&id))
            .map(|(joint, _)| *joint)
            .collect();
        for joint in broken {
            let Some(desc) = self.joints.get(&joint).map(|joined| joined.desc) else {
                continue;
            };
            match self.join(&desc) {
                Ok(held) => {
                    self.joints.insert(joint, Joined { desc, held });
                }
                Err(_) => {
                    self.joints.remove(&joint);
                }
            }
        }
        Ok(())
    }

    /// Sees to it that Jolt has a body as it is now.
    fn settle(&mut self, body: BodyId) -> Result<Option<oxijolt::BodyId>, PhysicsError> {
        if self.stale.remove(&body.0) {
            self.hand_over(body.0)?;
        }
        Ok(self.body(body)?.held)
    }

    fn weigh(&mut self, id: u64) {
        let Some(body) = self.bodies.get_mut(&id) else {
            return;
        };
        // What never moves is not weighed for Jolt, only for who asks.
        body.weight = Weight::of(&body.parts);
        if body.parts.is_empty() {
            self.bare.insert(id);
        } else {
            self.bare.remove(&id);
        }
        self.stale.insert(id);
    }

    /// Makes one of Jolt's joints. Both bodies have to be with Jolt.
    fn join(&mut self, desc: &JointDesc) -> Result<AnyConstraintId, PhysicsError> {
        let side = |id: BodyId| -> Result<_, PhysicsError> {
            let body = self.body(id)?;
            let held = body.held.ok_or_else(|| {
                PhysicsError::InvalidData("a body without a collider cannot be joined".to_owned())
            })?;
            let center_m = self.world.body(held).map_or(body.weight.center_m, |held| {
                let arm = dvec3(held.center_of_mass_position()) - dvec3(held.position());
                quat(held.rotation()).inverse().rotate(arm.as_vec3())
            });
            Ok((held, center_m))
        };
        let (first, first_center_m) = side(desc.first)?;
        let (second, second_center_m) = side(desc.second)?;
        let made: AnyConstraintId = match joint(desc, first_center_m, second_center_m) {
            Joint::Ball(settings) => self
                .world
                .create_constraint(first, second, &settings)
                .map_err(refused)?
                .into(),
            Joint::Hinge(settings) => self
                .world
                .create_constraint(first, second, &settings)
                .map_err(refused)?
                .into(),
        };
        Ok(made)
    }

    /// Tells the contacts who is joined, and has Jolt look at both bodies of `desc` again.
    fn tell_joined(&mut self, desc: &JointDesc) {
        self.touch.set_joined(
            self.joints
                .values()
                .map(|joined| (joined.desc.first.0, joined.desc.second.0)),
        );
        for id in [desc.first, desc.second] {
            if let Some(held) = self.bodies.get(&id.0).and_then(|body| body.held)
                && let Ok(mut body) = self.world.body_mut(held)
            {
                body.invalidate_contact_cache();
            }
        }
    }

    /// What a query may hit, besides `ignore`.
    fn filter<'a>(&self, ignore: Option<BodyId>, solid: &'a [ObjectLayer]) -> QueryFilter<'a> {
        let filter = if self.sensors == 0 {
            QueryFilter::new()
        } else {
            QueryFilter::new()
                .object_layers(solid)
                .child_groups(SOLID_ONLY)
        };
        match ignore.and_then(|body| self.bodies.get(&body.0)?.held) {
            Some(held) => filter.exclude_body(held),
            None => filter,
        }
    }

    /// Changes a body wherever it is: with Jolt by `change`, or else its own state by `keep`.
    fn change(
        &mut self,
        body: BodyId,
        change: impl FnOnce(&mut oxijolt::BodyMut<'_>) -> Result<(), oxijolt::BodyError>,
        keep: impl FnOnce(&mut BodyState),
    ) -> Result<(), PhysicsError> {
        match self.settle(body)? {
            Some(held) => {
                let mut held = self.world.body_mut(held).map_err(refused)?;
                change(&mut held).map_err(refused)
            }
            None => {
                let body = self
                    .bodies
                    .get_mut(&body.0)
                    .ok_or(PhysicsError::UnknownBody(body))?;
                keep(&mut body.state);
                Ok(())
            }
        }
    }

    /// Pushes a body, if it is one that can be.
    fn push(
        &mut self,
        body: BodyId,
        is_usable: bool,
        push: impl FnOnce(&mut oxijolt::BodyMut<'_>) -> Result<(), oxijolt::BodyError>,
    ) -> Result<(), PhysicsError> {
        if !self.body(body)?.is_pushed() || !is_usable {
            return Ok(());
        }
        self.change(body, push, |_| {})
    }

    /// Moves what Jolt does not have: by its own speed, and touching nothing.
    fn drift(&mut self, dt_seconds: f32) {
        for id in &self.bare {
            let Some(body) = self.bodies.get_mut(id) else {
                continue;
            };
            if body.desc.kind == BodyKind::Static {
                continue;
            }
            let transform = &mut body.state.transform;
            transform.translation += (body.state.linear_velocity * dt_seconds).as_dvec3();
            let turn = body.state.angular_velocity * dt_seconds;
            if let Some(axis) = turn.try_normalize() {
                transform.rotation = (ow_math::Quat::from_axis_angle(axis, turn.length())
                    * transform.rotation)
                    .normalize();
            }
        }
    }
}

/// A direction of unit length and how far to look along it, if they are of any use.
fn way(from: DVec3, direction: Vec3, max_distance_m: f64) -> Option<(Vec3, f32)> {
    let length = direction.length();
    if !length.is_finite() || length <= f32::EPSILON || !max_distance_m.is_finite() {
        return None;
    }
    let far_m = max_distance_m.min(FURTHEST_M) as f32;
    (is_in_reach(from) && far_m > 0.0).then_some((direction / length, far_m))
}

impl PhysicsPort for JoltPhysics {
    fn capabilities(&self) -> PhysicsCapabilities {
        PhysicsCapabilities {
            adapter_name: "jolt".to_owned(),
            collisions: true,
            continuous_collision: true,
            cross_platform_deterministic: false,
            triangle_meshes: true,
            height_fields: false,
            shape_casts: true,
            joints: true,
        }
    }

    fn set_gravity(&mut self, gravity: Vec3) {
        // One that is no number, or beyond all bounds, leaves it as it was.
        let _ = self.world.set_gravity(jolt(gravity));
    }

    fn set_surfaces(&mut self, surfaces: Surfaces) {
        if let Some(surfaces) = surfaces.usable() {
            self.touch.set_surfaces(surfaces);
        }
    }

    fn create_body(&mut self, desc: BodyDesc) -> Result<BodyId, PhysicsError> {
        desc.check()?;
        if !is_in_reach(desc.transform.translation) {
            return Err(PhysicsError::InvalidData(
                "a body is out of reach".to_owned(),
            ));
        }
        let id = self.allocate();
        let body = Body {
            desc,
            parts: Vec::new(),
            weight: Weight::default(),
            held: None,
            state: BodyState {
                transform: desc.transform,
                linear_velocity: desc.linear_velocity,
                angular_velocity: desc.angular_velocity,
                sleeping: false,
            },
        };
        self.bodies.insert(id, body);
        self.bare.insert(id);
        Ok(BodyId(id))
    }

    fn remove_body(&mut self, body: BodyId) -> Result<(), PhysicsError> {
        self.body(body)?;
        self.take_back(body.0);
        self.stale.remove(&body.0);
        self.bare.remove(&body.0);
        if let Some(gone) = self.bodies.remove(&body.0) {
            for part in &gone.parts {
                self.colliders.remove(&part.id);
                self.sensors -= usize::from(part.skin.sensor);
            }
        }
        let before = self.joints.len();
        self.joints
            .retain(|_, joined| ![joined.desc.first, joined.desc.second].contains(&body));
        if self.joints.len() != before {
            self.touch.set_joined(
                self.joints
                    .values()
                    .map(|joined| (joined.desc.first.0, joined.desc.second.0)),
            );
        }
        Ok(())
    }

    fn shape_maker(&self) -> ShapeMaker {
        maker()
    }

    fn add_collider(
        &mut self,
        body: BodyId,
        collider: ColliderDesc,
    ) -> Result<ColliderId, PhysicsError> {
        let kind = self.body(body)?.desc.kind;
        collider.check()?;
        let part = Part::new(self.next_id, &collider)?;
        if part.worked.is_mesh && kind == BodyKind::Dynamic {
            return Err(PhysicsError::Unsupported(
                "a triangle mesh on a body that is pushed about".to_owned(),
            ));
        }
        let id = self.allocate();
        if let Some(body) = self.bodies.get_mut(&body.0) {
            self.sensors += usize::from(part.skin.sensor);
            body.parts.push(part);
        }
        self.colliders.insert(id, body.0);
        self.weigh(body.0);
        Ok(ColliderId(id))
    }

    fn remove_collider(&mut self, collider: ColliderId) -> Result<(), PhysicsError> {
        let id = self
            .colliders
            .remove(&collider.0)
            .ok_or(PhysicsError::UnknownCollider(collider))?;
        if let Some(body) = self.bodies.get_mut(&id) {
            let sensors = &mut self.sensors;
            body.parts.retain(|part| {
                let stays = part.id != collider.0;
                *sensors -= usize::from(!stays && part.skin.sensor);
                stays
            });
        }
        self.weigh(id);
        Ok(())
    }

    fn create_joint(&mut self, desc: JointDesc) -> Result<JointId, PhysicsError> {
        if let Some(problem) = desc.problem() {
            return Err(PhysicsError::InvalidData(problem.to_owned()));
        }
        self.settle(desc.first)?;
        self.settle(desc.second)?;
        let held = self.join(&desc)?;
        let id = self.allocate();
        self.joints.insert(id, Joined { desc, held });
        self.tell_joined(&desc);
        Ok(JointId(id))
    }

    fn remove_joint(&mut self, joint: JointId) -> Result<(), PhysicsError> {
        let joined = self
            .joints
            .remove(&joint.0)
            .ok_or(PhysicsError::UnknownJoint(joint))?;
        let _ = self.world.remove_constraint(joined.held);
        self.tell_joined(&joined.desc);
        Ok(())
    }

    fn body_state(&self, body: BodyId) -> Result<BodyState, PhysicsError> {
        Ok(self.state_of(self.body(body)?))
    }

    fn set_body_transform(
        &mut self,
        body: BodyId,
        transform: Transform,
    ) -> Result<(), PhysicsError> {
        let is_usable = is_in_reach(transform.translation)
            && transform.rotation.to_array().iter().all(|q| q.is_finite());
        self.body(body)?;
        if !is_usable {
            return Err(PhysicsError::InvalidData(
                "a transform holds a number that is not finite or is out of reach".to_owned(),
            ));
        }
        self.change(
            body,
            |held| {
                held.set_position_and_rotation(
                    place(transform.translation),
                    jolt_turn(transform.rotation),
                    Activation::Activate,
                )
            },
            |state| state.transform = transform,
        )
    }

    fn set_body_velocity(
        &mut self,
        body: BodyId,
        linear: Vec3,
        angular: Vec3,
    ) -> Result<(), PhysicsError> {
        self.body(body)?;
        if !linear.is_finite() || !angular.is_finite() {
            return Err(PhysicsError::InvalidData(
                "a velocity is not a finite number".to_owned(),
            ));
        }
        self.change(
            body,
            |held| {
                held.set_linear_velocity(jolt(at_most(linear, MAX_LINEAR_VELOCITY)))?;
                held.set_angular_velocity(jolt(at_most(angular, MAX_ANGULAR_VELOCITY)))?;
                held.activate();
                Ok(())
            },
            |state| {
                state.linear_velocity = linear;
                state.angular_velocity = angular;
            },
        )
    }

    fn apply_force(&mut self, body: BodyId, force: Vec3) -> Result<(), PhysicsError> {
        self.push(body, force.is_finite(), |held| held.add_force(jolt(force)))
    }

    fn apply_force_at_point(
        &mut self,
        body: BodyId,
        force: Vec3,
        point: DVec3,
    ) -> Result<(), PhysicsError> {
        self.push(body, force.is_finite() && is_in_reach(point), |held| {
            held.add_force_at_point(jolt(force), place(point))
        })
    }

    fn apply_impulse(&mut self, body: BodyId, impulse: Vec3) -> Result<(), PhysicsError> {
        let most_ns = self.body(body)?.weight.mass_kg * MAX_VELOCITY_CHANGE;
        self.push(body, impulse.is_finite(), |held| {
            held.add_impulse(jolt(at_most(impulse, most_ns)))
        })
    }

    fn apply_torque(&mut self, body: BodyId, torque: Vec3) -> Result<(), PhysicsError> {
        self.push(body, torque.is_finite(), |held| {
            held.add_torque(jolt(torque))
        })
    }

    fn body_mass(&self, body: BodyId) -> Result<MassProperties, PhysicsError> {
        let body = self.body(body)?;
        let at = self.state_of(body).transform;
        Ok(MassProperties {
            mass_kg: body.weight.mass_kg,
            center_of_mass: at.translation + at.rotation.rotate(body.weight.center_m).as_dvec3(),
            inertia_kg_m2: body.weight.about_axes(),
        })
    }

    fn step(&mut self, dt_seconds: f32) {
        for id in std::mem::take(&mut self.stale) {
            // One that Jolt refuses stays with the adapter and touches nothing.
            let handed_over = self.hand_over(id);
            debug_assert!(handed_over.is_ok(), "{handed_over:?}");
        }
        if !dt_seconds.is_finite() || dt_seconds <= 0.0 {
            return;
        }
        let dt_seconds = dt_seconds.min(MAX_STEP_SECONDS);
        self.drift(dt_seconds);
        let looks = (dt_seconds / MOST_BETWEEN_LOOKS_S).ceil().max(1.0) as u32;
        // The only error is of a time too short for anything to move in.
        let _ = self.world.step_with_collision_steps(dt_seconds, looks);
        let events = self.world.take_events().contacts;
        let (world, bodies) = (&self.world, &self.bodies);
        let is_awake = |id: u64| {
            bodies
                .get(&id)
                .and_then(|body| world.body(body.held?).ok())
                .is_some_and(|held| held.is_active())
        };
        self.started
            .take(events, &self.touch, is_awake, &mut self.contacts);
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
        let (unit, far_m) = way(origin, direction, max_distance_m)?;
        let solid = [self.layers.still, self.layers.moving];
        let hit = self
            .world
            .cast_ray(
                &RayCast::new(place(origin), jolt(unit * far_m)),
                &self.filter(ignore, &solid),
            )
            .ok()??;
        let normal = vec3(hit.normal);
        let distance_m = f64::from(hit.distance);
        Some(RayHit {
            body: self.started.owner(hit.body)?,
            distance_m,
            point: origin + unit.as_dvec3() * distance_m,
            // Jolt gives the front of a triangle whichever side was hit.
            normal: if normal.dot(unit) > 0.0 {
                -normal
            } else {
                normal
            },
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
        let (unit, far_m) = way(from.translation, direction, max_distance_m)?;
        let swept = match shape {
            // Only solid shapes with a middle can be swept.
            Shape::TriangleMesh { .. } | Shape::HeightField { .. } | Shape::Ready(_) => {
                return None;
            }
            _ => work_out(shape).ok()?.shape,
        };
        let solid = [self.layers.still, self.layers.moving];
        let filter = self.filter(ignore, &solid);
        let cast = ShapeCast::new(
            &swept,
            place(from.translation),
            jolt_turn(from.rotation),
            jolt(unit * far_m),
        )
        .return_deepest_point(true)
        // Of a mesh alone: what has an inside is met from without.
        .collide_with_back_faces(true);
        // A shape already touching something may still move along it or away from it.
        let middle = from.translation;
        let stops = |hit: &oxijolt::ShapeCastHit| {
            if hit.fraction > 0.0 {
                return true;
            }
            let normal = vec3(hit.normal);
            let is_mesh = self
                .touch
                .skin(hit.body, hit.sub_shape_id)
                .is_some_and(|skin| skin.is_mesh);
            // Jolt goes by the way ahead: to it, what is across a triangle and leaves it by its
            // back is on its way in. It is on the side its middle is on.
            let is_behind = || (middle - dvec3(hit.point)).dot(normal.as_dvec3()) < 0.0;
            normal.dot(unit) < -INTO_SHARE && !(is_mesh && is_behind())
        };
        let first = self.world.cast_shape(&cast, &filter).ok()??;
        let hit = if stops(&first) {
            first
        } else {
            let all = self.world.cast_shape_all(&cast, &filter).ok()?;
            all.into_iter().find(stops)?
        };
        Some(ShapeHit {
            body: self.started.owner(hit.body)?,
            distance_m: f64::from(hit.distance),
            normal: vec3(hit.normal),
        })
    }

    fn set_origin(&mut self, _origin: DVec3) {
        // Places are kept in 64 bits: they are as fine here as anywhere.
    }

    fn body_count(&self) -> usize {
        self.bodies.len()
    }
}
