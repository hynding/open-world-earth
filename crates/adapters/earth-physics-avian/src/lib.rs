//! The physics port implemented with Avian.
//!
//! [`AvianPhysics`] is the second physics adapter: the same port as the
//! Rapier one, on a different engine, to show the core does not lean on
//! either. Avian keeps its bodies in a Bevy entity store, so this crate
//! holds a private store that nothing else sees, and steps it by hand. No
//! Avian or Bevy type appears in this crate's interface.
//!
//! Positions are kept in 32-bit numbers measured from a movable origin, as
//! in the Rapier adapter.

use avian3d::collider_tree::update_moved_collider_aabbs;
use avian3d::prelude::{
    AngularDamping, AngularVelocity, Collider, ColliderDensity, CollisionEventsEnabled,
    CollisionStart, ComputedAngularInertia, ComputedCenterOfMass, ComputedMass, ContactGraph,
    Forces, Friction, Gravity, GravityScale, JointCollisionDisabled, LinearDamping, LinearVelocity,
    LockedAxes, MassPropertyHelper, MaxAngularSpeed, MaxLinearSpeed, PhysicsPlugins, Position,
    Restitution, RevoluteJoint, RigidBody, Rotation, Sensor, ShapeCastConfig, Sleeping,
    SpatialQuery, SpatialQueryFilter, SphericalJoint, SweptCcd, TrimeshFlags, WriteRigidBodyForces,
};
use bevy::app::{App, TaskPoolPlugin};
use bevy::ecs::entity::{Entity, EntityHashMap, EntityHashSet};
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::Messages;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::ecs::system::{Query, SystemState};
use bevy::ecs::world::World;
use bevy::math::{Dir3, Quat as EngineQuat, Vec3 as EngineVec3};
use bevy::time::{Time, TimePlugin};
use bevy::transform::TransformPlugin;
use bevy::transform::components::Transform as EngineTransform;
use ow_math::{DVec3, Quat, Transform, Vec3};
use ow_port_physics::{
    BodyDesc, BodyId, BodyKind, BodyState, ColliderDesc, ColliderId, ContactEvent, JointDesc,
    JointId, JointKind, MassProperties, PhysicsCapabilities, PhysicsError, PhysicsPort, RayHit,
    ReadyShape, Shape, ShapeHit, ShapeMaker, Surfaces,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// The longest step taken at once, in seconds. A longer one is cut to
/// this, so a stalled frame cannot throw bodies through walls.
const MAX_STEP_SECONDS: f32 = 0.1;
/// The fastest a body goes, in metres per second, and turns, in radians per second. Light
/// bodies that are joined can be wound up without end; one that covers thousands of kilometres
/// in a step is looked for along all of them, and the step does not come to an end.
const MOST_M_S: f32 = 2000.0;
const MOST_RAD_S: f32 = 500.0;

/// The schedule the private store runs for one step.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Step;

/// The schedule that brings what queries search up to date with colliders
/// added or moved since the last step, without time passing.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Refresh;

fn engine(v: Vec3) -> EngineVec3 {
    EngineVec3::new(v.x, v.y, v.z)
}

fn vec3(v: EngineVec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn engine_quat(q: Quat) -> EngineQuat {
    let [x, y, z, w] = q.normalize().to_array();
    EngineQuat::from_xyzw(x, y, z, w)
}

fn quat(q: EngineQuat) -> Quat {
    Quat::from_xyzw(q.x, q.y, q.z, q.w)
}

/// One collider the adapter has made.
struct Held {
    /// The collider's entity.
    entity: Entity,
    /// The id of the body it is on.
    body: u64,
    /// The friction and the restitution it was made with.
    made: (f32, f32),
}

/// One body the adapter has made.
struct Body {
    /// The body's entity.
    entity: Entity,
    /// Its colliders: entity, offset from the body in metres, and turn.
    parts: Vec<(Entity, EngineVec3, EngineQuat)>,
}

/// One joint the adapter has made.
struct Joined {
    /// The joint's entity.
    entity: Entity,
    /// The ids of the bodies it holds.
    bodies: [u64; 2],
}

/// The private entity store and what is needed to ask it questions.
struct Store {
    world: World,
    queries: SystemState<SpatialQuery<'static, 'static>>,
    /// Whether a collider was added or moved since queries were last
    /// brought up to date.
    stale: bool,
}

impl Store {
    /// Brings what queries search up to date, if anything changed.
    fn refresh(&mut self) {
        if self.stale {
            self.world.run_schedule(Refresh);
            self.stale = false;
        }
    }
}

/// The store behind its lock, for a caller that holds the adapter itself.
fn open(store: &mut Mutex<Store>) -> &mut Store {
    store.get_mut().unwrap_or_else(PoisonError::into_inner)
}

/// A physics world simulated by Avian.
pub struct AvianPhysics {
    /// Queries are asked through `&self`, and the store has to be changed
    /// to answer them, so it sits behind a lock.
    store: Mutex<Store>,
    forces: SystemState<Query<'static, 'static, Forces>>,
    masses: SystemState<MassPropertyHelper<'static, 'static>>,
    /// The world position the store's numbers are measured from, in metres.
    origin: DVec3,
    /// An origin asked for while bodies exist; taken up at the next step,
    /// so that rays asked before it still see everything where it is.
    wanted_origin: Option<DVec3>,
    bodies: BTreeMap<u64, Body>,
    colliders: BTreeMap<u64, Held>,
    joints: BTreeMap<u64, Joined>,
    surfaces: Surfaces,
    /// The body each collider entity is on.
    owners: EntityHashMap<u64>,
    sensors: EntityHashSet,
    next_id: u64,
    contacts: Vec<ContactEvent>,
}

impl Default for AvianPhysics {
    fn default() -> Self {
        Self::new()
    }
}

impl AvianPhysics {
    /// An empty world with no gravity and its origin at the world's zero.
    pub fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            TimePlugin,
            TransformPlugin,
            PhysicsPlugins::new(Step),
        ));
        app.init_schedule(Step);
        app.init_schedule(Refresh);
        app.add_systems(Refresh, update_moved_collider_aabbs::<Collider>);
        app.insert_resource(Gravity(EngineVec3::ZERO));
        app.finish();
        app.cleanup();
        let mut world = std::mem::take(app.world_mut());
        let queries = SystemState::new(&mut world);
        let forces = SystemState::new(&mut world);
        let masses = SystemState::new(&mut world);
        Self {
            store: Mutex::new(Store {
                world,
                queries,
                stale: false,
            }),
            forces,
            masses,
            origin: DVec3::ZERO,
            wanted_origin: None,
            bodies: BTreeMap::new(),
            colliders: BTreeMap::new(),
            surfaces: Surfaces::default(),
            joints: BTreeMap::new(),
            owners: EntityHashMap::default(),
            sensors: EntityHashSet::default(),
            next_id: 1,
            contacts: Vec::new(),
        }
    }

    fn entity(&self, body: BodyId) -> Result<Entity, PhysicsError> {
        self.bodies
            .get(&body.0)
            .map(|held| held.entity)
            .ok_or(PhysicsError::UnknownBody(body))
    }

    /// The store, for a question asked through `&self`.
    fn look(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn local(&self, world: DVec3) -> EngineVec3 {
        engine((world - self.origin).as_vec3())
    }

    fn world_m(&self, local: EngineVec3) -> DVec3 {
        self.origin + vec3(local).as_dvec3()
    }

    /// The store's own form of a shape, or why it cannot be made.
    fn shape(shape: &Shape) -> Result<Collider, PhysicsError> {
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
            Shape::Sphere { radius_m } => Ok(Collider::sphere(positive(*radius_m, "a radius")?)),
            Shape::Cuboid { half_extents_m } => Ok(Collider::cuboid(
                positive(half_extents_m.x, "a half extent")? * 2.0,
                positive(half_extents_m.y, "a half extent")? * 2.0,
                positive(half_extents_m.z, "a half extent")? * 2.0,
            )),
            Shape::Capsule {
                half_height_m,
                radius_m,
            } => Ok(Collider::capsule(
                positive(*radius_m, "a radius")?,
                positive(*half_height_m, "a half height")? * 2.0,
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
                    .map(|[x, y, z]| EngineVec3::new(*x, *y, *z))
                    .collect();
                let triangles = indices.as_chunks::<3>().0.to_vec();
                // Without this a wheel or a ball rolling over the seam
                // between two flat triangles can catch on it.
                Collider::try_trimesh_with_config(
                    points,
                    triangles,
                    TrimeshFlags::FIX_INTERNAL_EDGES,
                )
                .map_err(|error| PhysicsError::InvalidData(format!("{error:?}")))
            }
            Shape::Ready(ready) => ready.get::<Collider>().cloned().ok_or_else(|| {
                PhysicsError::InvalidData("another adapter worked this shape out".to_owned())
            }),
            Shape::HeightField { .. } => Err(PhysicsError::Unsupported("height fields".to_owned())),
        }
    }

    /// Works a body's mass out again from the colliders on it now.
    fn weigh(&mut self, body: Entity) {
        let world = &mut open(&mut self.store).world;
        if let Ok(mut helper) = self.masses.get_mut(world) {
            helper.update_mass_properties(body);
        }
        self.masses.apply(world);
    }

    /// Lets the store settle what a new or removed entity changed, without
    /// time passing.
    fn settle(&mut self) {
        open(&mut self.store).world.flush();
    }

    /// The colliders a query must pass over: those of an ignored body.
    fn filter(&self, ignore: Option<BodyId>) -> SpatialQueryFilter {
        let passed = ignore
            .and_then(|body| self.bodies.get(&body.0))
            .into_iter()
            .flat_map(|held| held.parts.iter().map(|(entity, _, _)| *entity));
        SpatialQueryFilter::from_excluded_entities(passed)
    }

    /// Runs `with` on the forces of one dynamic body.
    fn push(
        &mut self,
        body: BodyId,
        with: impl FnOnce(&mut dyn FnMut(Push)),
    ) -> Result<(), PhysicsError> {
        let entity = self.entity(body)?;
        // A static or kinematic body has no forces to add to.
        if let Ok(mut query) = self.forces.get_mut(&mut open(&mut self.store).world)
            && let Ok(mut forces) = query.get_mut(entity)
        {
            with(&mut |push| match push {
                Push::Force(force) => forces.apply_force(force),
                Push::ForceAt(force, at) => forces.apply_force_at_point(force, at),
                Push::Impulse(impulse) => forces.apply_linear_impulse(impulse),
                Push::Torque(torque) => forces.apply_torque(torque),
            });
        }
        Ok(())
    }

    /// Moves the store's origin now, shifting every body the other way.
    fn take_up_origin(&mut self, origin: DVec3) {
        let shift = engine((self.origin - origin).as_vec3());
        self.origin = origin;
        if shift == EngineVec3::ZERO {
            return;
        }
        let world = &mut open(&mut self.store).world;
        for held in self.bodies.values() {
            if let Some(mut position) = world.get_mut::<Position>(held.entity) {
                position.0 += shift;
            }
            if let Some(mut transform) = world.get_mut::<EngineTransform>(held.entity) {
                transform.translation += shift;
            }
            for (part, _, _) in &held.parts {
                if let Some(mut position) = world.get_mut::<Position>(*part) {
                    position.0 += shift;
                }
            }
        }
    }
}

/// One push on a body, in the store's numbers.
enum Push {
    /// A force through the balance point, in newtons.
    Force(EngineVec3),
    /// A force in newtons at a point in the store's frame, in metres.
    ForceAt(EngineVec3, EngineVec3),
    /// An impulse through the balance point, in newton seconds.
    Impulse(EngineVec3),
    /// A turning force, in newton metres.
    Torque(EngineVec3),
}

impl PhysicsPort for AvianPhysics {
    fn capabilities(&self) -> PhysicsCapabilities {
        PhysicsCapabilities {
            adapter_name: "avian".to_owned(),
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
        if gravity.is_finite() {
            open(&mut self.store)
                .world
                .insert_resource(Gravity(engine(gravity)));
        }
    }

    fn set_surfaces(&mut self, surfaces: Surfaces) {
        let Some(surfaces) = surfaces.usable().filter(|new| *new != self.surfaces) else {
            return;
        };
        self.surfaces = surfaces;
        let world = &mut open(&mut self.store).world;
        for held in self.colliders.values() {
            let (friction, restitution) = held.made;
            if let Ok(mut collider) = world.get_entity_mut(held.entity) {
                collider.insert((
                    Friction::new(surfaces.friction(friction)),
                    Restitution::new(surfaces.restitution(restitution)),
                ));
            }
        }
    }

    fn create_body(&mut self, desc: BodyDesc) -> Result<BodyId, PhysicsError> {
        desc.check()?;
        let t = &desc.transform;
        let kind = match desc.kind {
            BodyKind::Static => RigidBody::Static,
            BodyKind::Dynamic => RigidBody::Dynamic,
            BodyKind::Kinematic => RigidBody::Kinematic,
        };
        let at = self.local(t.translation);
        let turned = engine_quat(t.rotation);
        let mut spawned = open(&mut self.store).world.spawn((
            kind,
            EngineTransform::from_translation(at).with_rotation(turned),
            Position(at),
            Rotation(turned),
            LinearVelocity(engine(desc.linear_velocity)),
            AngularVelocity(engine(desc.angular_velocity)),
            LinearDamping(desc.linear_damping.max(0.0)),
            AngularDamping(desc.angular_damping.max(0.0)),
            GravityScale(desc.gravity_scale),
            MaxLinearSpeed(MOST_M_S),
            MaxAngularSpeed(MOST_RAD_S),
        ));
        if desc.continuous_collision {
            spawned.insert(SweptCcd::default());
        }
        if desc.lock_rotation {
            spawned.insert(LockedAxes::ROTATION_LOCKED);
        }
        let entity = spawned.id();
        self.settle();
        let id = self.next_id;
        self.next_id += 1;
        self.bodies.insert(
            id,
            Body {
                entity,
                parts: Vec::new(),
            },
        );
        Ok(BodyId(id))
    }

    fn remove_body(&mut self, body: BodyId) -> Result<(), PhysicsError> {
        let entity = self.entity(body)?;
        self.bodies.remove(&body.0);
        let (owners, sensors) = (&mut self.owners, &mut self.sensors);
        self.colliders.retain(|_, held| {
            if held.body == body.0 {
                owners.remove(&held.entity);
                sensors.remove(&held.entity);
                false
            } else {
                true
            }
        });
        // Its joints go first, while both their bodies are there.
        let world = &mut open(&mut self.store).world;
        self.joints.retain(|_, joined| {
            let goes = joined.bodies.contains(&body.0);
            if goes {
                world.despawn(joined.entity);
            }
            !goes
        });
        // Its colliders are its children and go with it.
        world.despawn(entity);
        self.settle();
        Ok(())
    }

    fn shape_maker(&self) -> ShapeMaker {
        Arc::new(|shape| match Self::shape(&shape) {
            Ok(ready) => Shape::Ready(ReadyShape::new(ready)),
            Err(_) => shape,
        })
    }

    fn add_collider(
        &mut self,
        body: BodyId,
        collider: ColliderDesc,
    ) -> Result<ColliderId, PhysicsError> {
        let owner = self.entity(body)?;
        collider.check()?;
        let shape = Self::shape(&collider.shape)?;
        let offset = engine(collider.offset_m);
        let turn = engine_quat(collider.rotation);
        let store = open(&mut self.store);
        // Where the collider is now, so that a ray asked before the next
        // step finds it.
        let (at, turned) = match (
            store.world.get::<Position>(owner),
            store.world.get::<Rotation>(owner),
        ) {
            (Some(position), Some(rotation)) => {
                (position.0 + rotation.0 * offset, rotation.0 * turn)
            }
            _ => (offset, turn),
        };
        store.stale = true;
        let mut spawned = store.world.spawn((
            ChildOf(owner),
            EngineTransform::from_translation(offset).with_rotation(turn),
            Position(at),
            Rotation(turned),
            shape,
            ColliderDensity(collider.density_kg_m3.max(0.0)),
            Friction::new(self.surfaces.friction(collider.friction)),
            Restitution::new(self.surfaces.restitution(collider.restitution)),
            CollisionEventsEnabled,
        ));
        if collider.sensor {
            spawned.insert(Sensor);
        }
        let entity = spawned.id();
        if collider.sensor {
            self.sensors.insert(entity);
        }
        self.settle();
        // The port promises the mass as soon as the collider is on.
        self.weigh(owner);
        let id = self.next_id;
        self.next_id += 1;
        self.owners.insert(entity, body.0);
        if let Some(held) = self.bodies.get_mut(&body.0) {
            held.parts.push((entity, offset, turn));
        }
        self.colliders.insert(
            id,
            Held {
                entity,
                body: body.0,
                made: (collider.friction, collider.restitution),
            },
        );
        Ok(ColliderId(id))
    }

    fn remove_collider(&mut self, collider: ColliderId) -> Result<(), PhysicsError> {
        let held = self
            .colliders
            .remove(&collider.0)
            .ok_or(PhysicsError::UnknownCollider(collider))?;
        self.owners.remove(&held.entity);
        self.sensors.remove(&held.entity);
        open(&mut self.store).world.despawn(held.entity);
        self.settle();
        if let Some(owner) = self.bodies.get_mut(&held.body) {
            owner.parts.retain(|(entity, _, _)| *entity != held.entity);
            let owner = owner.entity;
            self.weigh(owner);
        }
        Ok(())
    }

    fn create_joint(&mut self, desc: JointDesc) -> Result<JointId, PhysicsError> {
        if let Some(problem) = desc.problem() {
            return Err(PhysicsError::InvalidData(problem.to_owned()));
        }
        let (first, second) = (self.entity(desc.first)?, self.entity(desc.second)?);
        let (at_first, at_second) = (engine(desc.first_anchor_m), engine(desc.second_anchor_m));
        let world = &mut open(&mut self.store).world;
        let entity = match desc.kind {
            JointKind::Ball {
                axis,
                swing_rad,
                twist_rad,
            } => {
                // Avian 0.8 opens its swing cone about an axis square to the
                // one it calls the twist axis, and measures the twist about
                // it too. The joint's frames are turned so that axis is the
                // port's.
                let middle = SphericalJoint::DEFAULT_TWIST_AXIS.any_orthonormal_vector();
                let turn =
                    EngineQuat::from_rotation_arc(middle, engine(axis.normalize_or(Vec3::Y)));
                world
                    .spawn((
                        SphericalJoint::new(first, second)
                            .with_local_anchor1(at_first)
                            .with_local_anchor2(at_second)
                            .with_local_basis1(turn)
                            .with_local_basis2(turn)
                            .with_swing_limits(-swing_rad, swing_rad)
                            .with_twist_limits(-twist_rad, twist_rad),
                        JointCollisionDisabled,
                    ))
                    .id()
            }
            JointKind::Hinge {
                axis,
                least_rad,
                most_rad,
            } => world
                .spawn((
                    RevoluteJoint::new(first, second)
                        .with_local_anchor1(at_first)
                        .with_local_anchor2(at_second)
                        .with_hinge_axis(engine(axis.normalize_or(Vec3::Y)))
                        .with_angle_limits(least_rad, most_rad),
                    JointCollisionDisabled,
                ))
                .id(),
        };
        self.settle();
        let id = self.next_id;
        self.next_id += 1;
        self.joints.insert(
            id,
            Joined {
                entity,
                bodies: [desc.first.0, desc.second.0],
            },
        );
        Ok(JointId(id))
    }

    fn remove_joint(&mut self, joint: JointId) -> Result<(), PhysicsError> {
        let joined = self
            .joints
            .remove(&joint.0)
            .ok_or(PhysicsError::UnknownJoint(joint))?;
        open(&mut self.store).world.despawn(joined.entity);
        self.settle();
        Ok(())
    }

    fn body_state(&self, body: BodyId) -> Result<BodyState, PhysicsError> {
        let entity = self.entity(body)?;
        let unknown = || PhysicsError::UnknownBody(body);
        let store = self.look();
        let world = &store.world;
        let position = world.get::<Position>(entity).ok_or_else(unknown)?;
        let rotation = world.get::<Rotation>(entity).ok_or_else(unknown)?;
        let linear = world
            .get::<LinearVelocity>(entity)
            .map_or(Vec3::ZERO, |v| vec3(v.0));
        let angular = world
            .get::<AngularVelocity>(entity)
            .map_or(Vec3::ZERO, |v| vec3(v.0));
        Ok(BodyState {
            transform: Transform::from_translation(self.world_m(position.0))
                .with_rotation(quat(rotation.0)),
            linear_velocity: linear,
            angular_velocity: angular,
            sleeping: world.get::<Sleeping>(entity).is_some(),
        })
    }

    fn set_body_transform(
        &mut self,
        body: BodyId,
        transform: Transform,
    ) -> Result<(), PhysicsError> {
        let entity = self.entity(body)?;
        let at = self.local(transform.translation);
        let turned = engine_quat(transform.rotation);
        if !at.is_finite() || !turned.is_finite() {
            return Err(PhysicsError::InvalidData(
                "a transform holds a number that is not finite".to_owned(),
            ));
        }
        let store = open(&mut self.store);
        store
            .world
            .entity_mut(entity)
            .insert((
                Position(at),
                Rotation(turned),
                EngineTransform::from_translation(at).with_rotation(turned),
            ))
            .remove::<Sleeping>();
        // Its colliders go with it at once, for rays asked before the
        // next step.
        if let Some(held) = self.bodies.get(&body.0) {
            for (part, offset, turn) in &held.parts {
                store
                    .world
                    .entity_mut(*part)
                    .insert((Position(at + turned * *offset), Rotation(turned * *turn)));
            }
        }
        store.stale = true;
        self.settle();
        Ok(())
    }

    fn set_body_velocity(
        &mut self,
        body: BodyId,
        linear: Vec3,
        angular: Vec3,
    ) -> Result<(), PhysicsError> {
        let entity = self.entity(body)?;
        if !linear.is_finite() || !angular.is_finite() {
            return Err(PhysicsError::InvalidData(
                "a velocity is not a finite number".to_owned(),
            ));
        }
        open(&mut self.store)
            .world
            .entity_mut(entity)
            .insert((
                LinearVelocity(engine(linear)),
                AngularVelocity(engine(angular)),
            ))
            .remove::<Sleeping>();
        self.settle();
        Ok(())
    }

    fn apply_force(&mut self, body: BodyId, force: Vec3) -> Result<(), PhysicsError> {
        let finite = force.is_finite();
        self.push(body, |apply| {
            if finite {
                apply(Push::Force(engine(force)));
            }
        })
    }

    fn apply_force_at_point(
        &mut self,
        body: BodyId,
        force: Vec3,
        point: DVec3,
    ) -> Result<(), PhysicsError> {
        let at = self.local(point);
        let finite = force.is_finite() && at.is_finite();
        self.push(body, |apply| {
            if finite {
                apply(Push::ForceAt(engine(force), at));
            }
        })
    }

    fn apply_impulse(&mut self, body: BodyId, impulse: Vec3) -> Result<(), PhysicsError> {
        let finite = impulse.is_finite();
        self.push(body, |apply| {
            if finite {
                apply(Push::Impulse(engine(impulse)));
            }
        })
    }

    fn apply_torque(&mut self, body: BodyId, torque: Vec3) -> Result<(), PhysicsError> {
        let finite = torque.is_finite();
        self.push(body, |apply| {
            if finite {
                apply(Push::Torque(engine(torque)));
            }
        })
    }

    fn body_mass(&self, body: BodyId) -> Result<MassProperties, PhysicsError> {
        let entity = self.entity(body)?;
        let unknown = || PhysicsError::UnknownBody(body);
        let store = self.look();
        let world = &store.world;
        let mass = world.get::<ComputedMass>(entity).ok_or_else(unknown)?;
        let centre = world
            .get::<ComputedCenterOfMass>(entity)
            .ok_or_else(unknown)?;
        let inertia = world
            .get::<ComputedAngularInertia>(entity)
            .ok_or_else(unknown)?;
        let position = world.get::<Position>(entity).ok_or_else(unknown)?;
        let rotation = world.get::<Rotation>(entity).ok_or_else(unknown)?;
        // About the body's own axes, which for the symmetric bodies the
        // core builds are its principal axes.
        let principal = inertia.tensor().diagonal();
        Ok(MassProperties {
            mass_kg: mass.value(),
            center_of_mass: self.world_m(position.0 + rotation.0 * centre.0),
            inertia_kg_m2: vec3(principal),
        })
    }

    fn step(&mut self, dt_seconds: f32) {
        if !dt_seconds.is_finite() || dt_seconds <= 0.0 {
            return;
        }
        if let Some(origin) = self.wanted_origin.take() {
            self.take_up_origin(origin);
        }
        let step = Duration::from_secs_f32(dt_seconds.min(MAX_STEP_SECONDS));
        let store = open(&mut self.store);
        store.world.resource_mut::<Time>().advance_by(step);
        store.world.run_schedule(Step);
        store.stale = false;
        let started: Vec<CollisionStart> = store
            .world
            .resource_mut::<Messages<CollisionStart>>()
            .drain()
            .collect();
        let graph = store.world.get_resource::<ContactGraph>();
        for start in started {
            let (Some(first), Some(second)) = (
                self.owners.get(&start.collider1),
                self.owners.get(&start.collider2),
            ) else {
                continue;
            };
            let impulse_ns = graph
                .and_then(|graph| graph.get(start.collider1, start.collider2))
                .map_or(0.0, |(_, pair)| pair.total_normal_impulse_magnitude());
            self.contacts.push(ContactEvent {
                first: BodyId(*first),
                second: BodyId(*second),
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
        let from = self.local(origin);
        if !from.is_finite() {
            return None;
        }
        let along = Dir3::new(engine(unit)).ok()?;
        let filter = self.filter(ignore);
        let mut store = self.look();
        store.refresh();
        let Store { world, queries, .. } = &mut *store;
        let query = queries.get(world).ok()?;
        let hit = query.cast_ray_predicate(
            from,
            along,
            max_distance_m.max(0.0) as f32,
            true,
            &filter,
            &|entity| !self.sensors.contains(&entity),
        )?;
        let distance_m = f64::from(hit.distance);
        Some(RayHit {
            body: BodyId(*self.owners.get(&hit.entity)?),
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
        let start = self.local(from.translation);
        let turned = engine_quat(from.rotation);
        if !start.is_finite() || !turned.is_finite() {
            return None;
        }
        let along = Dir3::new(engine(direction / length)).ok()?;
        let config = ShapeCastConfig {
            max_distance: max_distance_m.max(0.0) as f32,
            target_distance: 0.0,
            compute_contact_on_penetration: true,
            // A shape already touching something may still move away from it.
            ignore_origin_penetration: true,
        };
        let filter = self.filter(ignore);
        let mut store = self.look();
        store.refresh();
        let Store { world, queries, .. } = &mut *store;
        let query = queries.get(world).ok()?;
        let hit = query.cast_shape_predicate(
            &swept,
            start,
            turned,
            along,
            &config,
            &filter,
            &|entity| !self.sensors.contains(&entity),
        )?;
        Some(ShapeHit {
            body: BodyId(*self.owners.get(&hit.entity)?),
            distance_m: f64::from(hit.distance),
            normal: vec3(hit.normal1),
        })
    }

    fn set_origin(&mut self, origin: DVec3) {
        if !(origin.x.is_finite() && origin.y.is_finite() && origin.z.is_finite()) {
            return;
        }
        if self.bodies.is_empty() {
            self.origin = origin;
            self.wanted_origin = None;
        } else {
            self.wanted_origin = Some(origin);
        }
    }

    fn body_count(&self) -> usize {
        self.bodies.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_conformance::check_physics;
    use ow_runtime::play::check::{
        CROWD, check_along, check_animals, check_apart, check_asking, check_bench, check_berth,
        check_blackout, check_blast, check_block, check_boat_deck, check_body_lead, check_breach,
        check_breakdown, check_bridge, check_brigade, check_broken_bridge, check_broken_landmark,
        check_bucket, check_bus, check_bus_line, check_buskers, check_cab, check_car_fire,
        check_car_kinds, check_car_ramps, check_car_wash, check_carousel, check_carpentry,
        check_caves, check_changes, check_charging, check_climb, check_collapse, check_collection,
        check_collide, check_company, check_concert, check_craft_fire, check_craft_lead,
        check_crash, check_crossing, check_crowd_timed, check_cycle, check_daily, check_damage,
        check_day, check_death, check_deck, check_detector, check_dig, check_diving, check_dock,
        check_drive_lead, check_drop_tower, check_equipment, check_escalator, check_far_rescue,
        check_fares, check_felling, check_fence, check_fence_by_hand, check_fetch, check_film,
        check_finds_together, check_fire, check_fishing, check_fitting, check_fixtures,
        check_flats, check_flats_together, check_flowers, check_followed_in, check_garage,
        check_garden_wall, check_gas, check_gear, check_golf, check_ground_below, check_groups,
        check_halls, check_handover, check_haul, check_haulout, check_heavy_helicopter,
        check_helicopter, check_hillside, check_hitch, check_home, check_horse, check_hurt,
        check_hydrant, check_ice_cream, check_indoors, check_inspect, check_jet, check_jet_ski,
        check_jobs, check_jump, check_junctions, check_kerb, check_knock, check_ladder, check_lamp,
        check_lamp_shot, check_landmark, check_laps, check_large_collapse, check_law,
        check_left_at_work, check_lift, check_lines, check_low, check_machine_workers,
        check_machines, check_mail, check_manners, check_market, check_medics, check_meters,
        check_missions, check_nature, check_occasions, check_off_road, check_onlookers,
        check_orchard, check_paddleboard, check_parking, check_parts, check_pass, check_patrol,
        check_pet, check_pets, check_phone, check_pile, check_play, check_playground, check_pool,
        check_poor_lines, check_power_pole, check_pursuit, check_quake, check_quarters, check_race,
        check_ragdoll, check_railway, check_rebuilding, check_refresh, check_refuel, check_rejoin,
        check_rescue, check_rescuers, check_rewind, check_riders, check_rides_together, check_rip,
        check_roadside, check_rope_crew, check_rough_street, check_round, check_roundabout,
        check_sail, check_sandcastle, check_scenes, check_scooter, check_seaplane, check_search,
        check_session, check_shared, check_shove, check_shutters, check_skateboard, check_skunks,
        check_slide, check_snakes, check_solid, check_sound, check_spikes, check_spikes_in_traffic,
        check_sport, check_stands, check_station_bays, check_stations, check_street_life,
        check_street_things, check_street_trouble, check_strike, check_struck_neighbour,
        check_stuck, check_stuck_lift, check_stunts, check_sub, check_surf, check_surge,
        check_surprises, check_swim_lead, check_theft, check_thicket, check_tide, check_together,
        check_tow, check_tow_in, check_town, check_train, check_tram, check_tram_driver,
        check_tram_riders, check_treetops, check_truck, check_tunnel, check_turnover, check_visits,
        check_voice, check_voice_across, check_volley, check_walls, check_warmth, check_water_main,
        check_waves, check_wheel, check_window_shot, check_windsurfer, check_wishes, check_works,
        check_yard_sale, check_yards,
    };

    #[test]
    fn avian_passes_the_physics_conformance_checks() {
        let mut physics = AvianPhysics::new();
        check_physics(&mut physics).into_result().unwrap();
    }

    #[test]
    fn a_player_walks_drives_swims_and_is_stopped_by_a_wall_on_avian() {
        let report = check_play(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.drove_m > 30.0 && report.swam_m > 3.0, "{report:?}");
        // The walker is stopped by the wall of the house, about the width
        // of their own body short of it.
        assert!(
            report
                .wall_gap_m
                .is_some_and(|gap_m| (0.0..1.0).contains(&gap_m)),
            "{report:?}"
        );
    }

    #[test]
    fn a_pilot_jumps_glides_parachutes_into_the_sea_and_dives_on_avian() {
        let report = check_jump(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.jumped_from_m > 600.0, "{report:?}");
        assert!(report.health > 0.99, "{report:?}");
    }

    #[test]
    fn the_jetpack_motorcycle_grappling_line_and_boat_work_on_avian() {
        let report = check_gear(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.fuel_used > 0.0, "{report:?}");
        // Avian gives the house a wall for the line to hook.
        assert!(
            report.grapple_lift_m.is_some_and(|lift_m| lift_m > 0.5),
            "{report:?}"
        );
    }

    #[test]
    fn a_player_asks_the_way_walks_into_a_shop_and_buys_water_on_avian() {
        let report = check_town(|| Box::new(AvianPhysics::new())).unwrap();
        // Through the doorway and over the shop's floor, not through a wall.
        assert!(report.inside_m > 1.0, "{report:?}");
        assert_eq!(
            report.money_left_cents,
            25_000 + report.earned_cents - report.paid_cents
        );
        assert!(report.stamina.1 > report.stamina.0, "{report:?}");
    }

    #[test]
    fn a_felled_tree_stays_down_through_a_dropped_tile_and_a_save_on_avian() {
        let report = check_damage(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.felled >= 1 && report.pieces >= 2, "{report:?}");
        // The trunk is solid here, and still the car goes on through it.
        assert!(
            report.kept_m_s > 1.0 && report.kept_m_s < report.struck_at_m_s,
            "{report:?}"
        );
    }

    #[test]
    fn a_grove_burns_on_a_dry_wind_and_a_storm_puts_a_fire_out_on_avian() {
        let report = check_fire(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(
            report.most_burning >= 5 && report.burnt_out >= 1,
            "{report:?}"
        );
        assert!(report.health_lost > 0.05, "{report:?}");
    }

    #[test]
    fn a_car_crashed_through_trees_is_damaged_and_mended_on_avian() {
        let report = check_crash(Box::new(AvianPhysics::new())).unwrap();
        assert!(
            report.car_left < 0.97 && report.driver_lost > 0.0,
            "{report:?}"
        );
        assert!(report.mending_cents > 0, "{report:?}");
    }

    #[test]
    fn a_car_knocks_a_hole_in_a_timber_wall_and_is_stopped_by_it_on_avian() {
        let report = check_breach(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.holes, 1, "{report:?}");
        assert!(report.pieces >= 2, "{report:?}");
        // The wall is still solid: the car does not carry on through it.
        assert!(report.after_m_s < 3.0, "{report:?}");
    }

    #[test]
    fn a_cabin_falls_into_a_heap_that_can_be_walked_on() {
        let report = check_collapse(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.walked_in_m > 1.0, "{report:?}");
        println!("{report:?}");
    }

    #[test]
    fn a_large_building_comes_down_a_wing_at_a_time() {
        let report = check_large_collapse(|| Box::new(AvianPhysics::new())).unwrap();
        println!("{report:?}");
    }

    #[test]
    fn a_bench_and_a_cabin_come_apart_by_hand() {
        let report = check_apart(|| Box::new(AvianPhysics::new())).unwrap();
        println!("{report:?}");
    }

    #[test]
    fn someone_struck_by_a_car_goes_down_and_gets_up_on_avian() {
        let report = check_knock(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(
            report.knocked >= 1 && report.most_fleeing >= 1,
            "{report:?}"
        );
        assert_eq!(report.knocked_with_conflict_off, 0, "{report:?}");
        assert_eq!(
            report.people_before_and_after.0, report.people_before_and_after.1,
            "{report:?}"
        );
        assert!(report.thrown_m > 1.0, "{report:?}");
        assert!(
            report.fall_health_left > 0.0 && report.fall_health_left < 1.0,
            "{report:?}"
        );
    }

    #[test]
    fn someone_knocked_down_falls_limb_by_limb_on_avian() {
        let report = check_ragdoll(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.limp, "{report:?}");
        assert!(report.neck_most_m > 0.1, "{report:?}");
        assert!(report.thrown_m > 1.0, "{report:?}");
    }

    #[test]
    fn tools_shots_nets_and_holds_do_what_they_should_on_avian() {
        let report = check_equipment(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.hits >= 1 && report.painted >= 1, "{report:?}");
        assert!(report.shots < 40, "{report:?}");
        assert!(report.bought_back < 0.7, "{report:?}");
    }

    #[test]
    fn loose_things_are_lifted_thrown_and_towed_on_avian() {
        let report = check_haul(Box::new(AvianPhysics::new())).unwrap().unwrap();
        assert!(report.threw_m > 4.0 && report.towed_m > 20.0, "{report:?}");
    }

    #[test]
    fn a_world_is_made_the_moon_and_what_is_loose_floats_in_its_sea() {
        let report = check_nature(|| Box::new(AvianPhysics::new())).unwrap();
        println!("{report:?}");
        let afloat = report.afloat.unwrap();
        assert!(afloat.things >= 5, "{report:?}");
    }

    #[test]
    fn a_fence_is_cut_and_mended_by_hand_on_avian() {
        check_fence_by_hand(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_player_climbs_outdoor_steps_to_a_courtyard_and_walks_under_a_house_on_stilts_on_avian() {
        let report = check_hillside(|| Box::new(AvianPhysics::new())).unwrap();
        assert!((4.0..6.0).contains(&report.climbed_m), "{report:?}");
        assert!(report.climbed_s < 15.0, "{report:?}");
    }

    #[test]
    fn a_car_pulls_a_trailer_and_a_truck_lifts_a_car_on_avian() {
        let report = check_hitch(|| Box::new(AvianPhysics::new())).unwrap();
        eprintln!("{report:?}");
    }

    #[test]
    fn what_waits_in_the_yards_is_taken_on_avian() {
        let report = check_yards(Box::new(AvianPhysics::new())).unwrap();
        eprintln!("{report:?}");
    }

    #[test]
    fn a_car_tows_another_on_avian() {
        check_tow(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn company_rides_sails_and_crosses_over_on_avian() {
        check_along(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn someone_comes_along_and_people_remember_on_avian() {
        check_company(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn people_stop_for_music_on_the_street_on_avian() {
        check_buskers(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn traffic_goes_on_slowly_over_spikes() {
        check_spikes_in_traffic(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn townspeople_take_the_tram() {
        check_tram_riders(Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_street_market_is_held_and_sells() {
        check_market(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_band_plays_on_a_solid_stage() {
        check_concert(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn bars_are_full_goods_are_brought_and_quarrels_are_calmed() {
        check_street_life(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn shops_come_and_go_and_festivals_are_held() {
        check_turnover(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn houses_are_taken_down_and_built_anew() {
        check_rebuilding(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_bank_comes_down_after_days_of_rain() {
        let report = check_slide(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.on_the_road >= 2, "{report:?}");
    }

    #[test]
    fn an_escalator_carries_someone_who_stands_still_up_to_the_platform() {
        let report = check_escalator(|| Box::new(AvianPhysics::new())).unwrap();
        assert!((report.carried_m_s - 0.424).abs() < 0.02, "{report:?}");
        assert!(report.jolt_m < 0.1, "{report:?}");
    }

    #[test]
    fn people_walk_into_caves_and_over_them_and_swim_through_arches() {
        let report = check_caves(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(
            report.under_m > 9.0 && report.past_end_m > -1.0,
            "{report:?}"
        );
        assert!(report.wall_m > 1.5, "{report:?}");
    }

    #[test]
    fn a_car_drives_through_a_tunnel_and_people_walk_over_it() {
        let report = check_tunnel(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.driven_under_m > 6.0, "{report:?}");
    }

    #[test]
    fn whoever_falls_into_a_pool_swims_and_climbs_out() {
        let report = check_pool(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.climbed_out, "{report:?}");
    }

    #[test]
    fn someone_who_keeps_low_slides_goes_under_things_hangs_and_rolls() {
        let report = check_low(|| Box::new(AvianPhysics::new())).unwrap();
        assert!((1.8..2.4).contains(&report.hung_m), "{report:?}");
        assert!(report.health.0 > report.health.1, "{report:?}");
    }

    #[test]
    fn a_ladder_leads_down_a_pier_to_the_sea_and_up_again() {
        let report = check_ladder(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.up_s > 8.0 && report.down_s > 8.0, "{report:?}");
    }

    #[test]
    fn the_badly_hurt_are_fetched_and_are_well_again() {
        let report = check_hurt(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.lay_s > 5.0 && report.bill_cents > 0, "{report:?}");
    }

    #[test]
    fn whoever_dies_goes_on_as_somebody_else_or_begins_again() {
        let report = check_death(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(
            report.goes_on_m > 1.0 && report.pocket_cents > 0,
            "{report:?}"
        );
    }

    #[test]
    fn the_police_look_where_they_saw_somebody_and_more_of_them_come() {
        let report = check_search(|| Box::new(AvianPhysics::new())).unwrap();
        // Behind a house nobody sees the player until they have come round it.
        assert!(report.hidden_s > 2.0, "{report:?}");
        assert_eq!(report.most_officers, 3, "{report:?}");
    }

    #[test]
    fn whoever_is_stuck_on_a_cliff_or_out_at_sea_is_fetched() {
        let report = check_far_rescue(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.helicopter_s > 20.0, "{report:?}");
    }

    #[test]
    fn players_bring_others_in_with_a_boat_and_a_helicopter() {
        check_rescuers(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_crew_with_ropes_brings_people_up_a_cliff() {
        check_rope_crew(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_wing_that_falls_strikes_the_building_beside_it() {
        check_struck_neighbour(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn whoever_rings_in_a_stuck_lift_is_helped() {
        check_stuck_lift(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn an_ambulance_sets_out_from_its_station() {
        check_stations(Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_shop_shuts_for_the_night() {
        let report = check_shutters(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.stopped_m > 0.0, "{report:?}");
    }

    #[test]
    fn an_ambulance_leaves_its_bay_and_backs_in_again() {
        let report = check_station_bays(Box::new(AvianPhysics::new())).unwrap();
        eprintln!("{report:?}");
        assert!(report.home_s > 10.0, "{report:?}");
    }

    #[test]
    fn swimmers_in_trouble_are_brought_in() {
        let report = check_rescue(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.lifeguard_s > 20.0, "{report:?}");
    }

    #[test]
    fn sea_lions_leave_the_beach_to_whoever_walks_up() {
        let report = check_haulout(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.came_within_m > 8.0, "{report:?}");
    }

    #[test]
    fn a_line_from_a_launcher_winds_a_car_in() {
        let report = check_lines(Box::new(AvianPhysics::new())).unwrap().unwrap();
        assert!(report.came_m > 4.0, "{report:?}");
    }

    #[test]
    fn a_tree_comes_down_to_an_axe() {
        let report = check_felling(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.blows >= 3, "{report:?}");
    }

    #[test]
    fn a_car_left_behind_is_brought_by_phone() {
        let report = check_fetch(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.cost_cents, 1_200, "{report:?}");
    }

    #[test]
    fn a_mission_goes_wrong_is_kept_and_ends_as_the_player_decides() {
        check_missions(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn whoever_is_stuck_gets_out_by_phone() {
        let report = check_stuck(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.in_car_m.is_some(), "{report:?}");
    }

    #[test]
    fn whoever_loses_the_connection_comes_back_by_themselves() {
        let report = check_rejoin(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.silent_for_s < 5.0, "{report:?}");
    }

    #[test]
    fn people_in_a_clinic_answer_what_they_are_asked() {
        let report = check_asking(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.typed == 5 && report.answered > 12, "{report:?}");
    }

    #[test]
    fn a_clinic_and_a_restaurant_are_walked_into_and_used() {
        let report = check_halls(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.sitting > 0 && report.paid_cents > 0, "{report:?}");
    }

    #[test]
    fn officers_follow_a_player_up_the_stairs_and_look_for_them_there() {
        let report = check_followed_in(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.storeys_looked >= 3, "{report:?}");
        assert!(report.on_roof_m < 40.0 && report.lost_s > 5.0, "{report:?}");
    }

    #[test]
    fn flats_on_upper_floors_are_reached_by_stairs_and_lift() {
        let report = check_flats(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.climbed_m > 2.5 && report.rode_m > 6.0, "{report:?}");
        assert!(report.came_to_roof, "{report:?}");
    }

    #[test]
    fn two_players_ride_one_lift_to_floors_of_their_own() {
        let report = check_flats_together(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.let_out_s > 3.5, "{report:?}");
        assert!(report.back_within_m < 2.0, "{report:?}");
    }

    #[test]
    fn two_players_share_a_tent_a_purse_and_a_question() {
        let report = check_finds_together(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.lay_apart_m > 0.4, "{report:?}");
        assert!(report.purse_cents > 0 && report.picked > 0, "{report:?}");
    }

    #[test]
    fn whoever_leaves_on_a_ride_comes_back_beside_it() {
        let report = check_rides_together(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.sat_apart_m > 0.7, "{report:?}");
        assert!(report.off_track_m > 1.6, "{report:?}");
    }

    #[test]
    fn a_lift_goes_to_the_roof_of_a_tower_and_back() {
        let report = check_lift(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.stood, "{report:?}");
    }

    #[test]
    fn families_and_visitors_keep_together() {
        let report = check_groups(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.visitors >= 5 && report.told >= 1, "{report:?}");
    }

    #[test]
    fn cars_stop_before_a_school_and_people_move_house() {
        let report = check_changes(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.cars.0 > report.cars.1, "{report:?}");
    }

    #[test]
    fn a_player_runs_a_race() {
        let report = check_race(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.racing >= 5 && report.jogging >= 1, "{report:?}");
    }

    #[test]
    fn a_swimmer_climbs_onto_a_boat_and_stands_on_its_deck() {
        let report = check_boat_deck(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.stood_m.is_some_and(|up| up > 0.1), "{report:?}");
    }

    #[test]
    fn people_shop_come_home_and_meet() {
        let report = check_daily(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.inside >= 1 && report.hid >= 1, "{report:?}");
    }

    #[test]
    fn people_stop_and_film_a_fire() {
        let report = check_onlookers(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.most >= 2 && report.filming >= 1, "{report:?}");
    }

    #[test]
    fn a_player_is_in_a_film_for_pay() {
        let report = check_film(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.paid_cents, 5_000, "{report:?}");
    }

    #[test]
    fn a_water_main_bursts_under_the_road() {
        let report = check_water_main(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.after_quake_s >= 2.0, "{report:?}");
    }

    #[test]
    fn water_shoots_out_of_a_hydrant_a_car_knocks_off() {
        let report = check_hydrant(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.thrown >= 1 && report.ran_s > 5.0, "{report:?}");
    }

    #[test]
    fn a_rattlesnake_warns_before_it_bites() {
        let report = check_snakes(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.warned_at_m > 2.0, "{report:?}");
        assert!(report.health_left > 0.5, "{report:?}");
    }

    #[test]
    fn a_cab_comes_and_drives_a_player() {
        let report = check_cab(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.took_s.1 > 10.0, "{report:?}");
    }

    #[test]
    fn a_thief_is_caught_and_the_bag_brought_back() {
        let report = check_theft(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.reward_cents > 0, "{report:?}");
    }

    #[test]
    fn a_metal_detector_finds_what_somebody_lost() {
        let report = check_detector(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.spadefuls > 0, "{report:?}");
    }

    #[test]
    fn a_skunk_sprays_who_comes_too_near() {
        let report = check_skunks(|| Box::new(AvianPhysics::new())).unwrap();
        assert!((0.3..3.0).contains(&report.sprayed_at_m), "{report:?}");
    }

    #[test]
    fn a_player_does_everyday_jobs_and_owns_a_shop() {
        let report = check_jobs(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.orders >= 2, "{report:?}");
    }

    #[test]
    fn a_player_drives_somebody_for_money() {
        let report = check_fares(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.paid_cents >= 310, "{report:?}");
    }

    #[test]
    fn a_phone_tells_the_weather_and_calls_a_cab() {
        let report = check_phone(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.fare_cents > 310, "{report:?}");
    }

    #[test]
    fn a_fire_engine_puts_out_burning_trees() {
        let report = check_brigade(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.put_out, 3, "{report:?}");
    }

    #[test]
    fn ledges_are_climbed_and_fences_vaulted() {
        let report = check_climb(|| Box::new(AvianPhysics::new())).unwrap();
        assert!((report.stood_m - 2.1).abs() < 0.5, "{report:?}");
    }

    #[test]
    fn low_drivers_fill_up_and_charge_on_this_physics() {
        let report = check_refuel(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.nearest_pump_m > 1.5, "{report:?}");
    }

    #[test]
    fn a_player_helps_at_the_roadside_on_this_physics() {
        let report = check_roadside(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.for_wheel_cents > 2_500, "{report:?}");
    }

    #[test]
    fn a_tow_truck_brings_a_broken_car_in_on_this_physics() {
        let report = check_tow_in(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.paid_cents >= 6_000, "{report:?}");
    }

    #[test]
    fn a_car_breaks_down_and_a_player_gets_it_going() {
        let report = check_breakdown(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.rounded >= 2 && report.paid_cents > 0, "{report:?}");
    }

    #[test]
    fn vehicles_lose_parts_and_go_without_them_until_they_are_mended() {
        let report = check_parts(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.off_cars >= 2, "{report:?}");
        assert!(
            report.off_motorcycle.is_some_and(|off| off >= 1),
            "{report:?}"
        );
    }

    #[test]
    fn a_lane_is_closed_for_works_and_cars_go_by() {
        let report = check_works(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.beside_s >= 5, "{report:?}");
    }

    #[test]
    fn an_ambulance_comes_to_someone_taken_ill() {
        let report = check_medics(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.at_the_side >= 1, "{report:?}");
    }

    #[test]
    fn the_police_close_the_road_ahead_of_who_drives_on() {
        let report = check_block(|| Box::new(AvianPhysics::new())).unwrap();
        println!("avian: {report:?}");
        // The cars are solid: nobody drives through them.
        assert!(report.past_m < 6.0, "{report:?}");
    }

    #[test]
    fn police_on_patrol_stop_who_drives_over_a_red_light_or_too_fast() {
        let report = check_patrol(|| Box::new(AvianPhysics::new())).unwrap();
        println!("avian: {report:?}");
        assert!(report.red_light_cents > report.too_fast_cents, "{report:?}");
    }

    #[test]
    fn a_police_car_comes_after_a_player_who_drives() {
        let report = check_pursuit(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.took_s > 5.0, "{report:?}");
    }

    #[test]
    fn cold_water_and_hot_days_take_the_breath_away() {
        check_warmth(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_rip_current_pulls_out_and_is_left_sideways() {
        check_rip(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_roof_carries_whoever_stands_on_it() {
        check_stands(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_horse_walks_trots_gallops_and_stops() {
        check_horse(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_bicycle_on_hire_goes_back_to_its_dock() {
        check_dock(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_scooter_is_hired_by_the_minute() {
        check_scooter(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn gathered_gas_goes_off_with_avian() {
        let report = check_blast(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.thrown_m < 15.0, "{report:?}");
    }

    #[test]
    fn gas_leaks_burns_and_is_shut_off_with_avian() {
        check_gas(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_car_finds_earth_and_sand_harder_than_a_road_on_avian() {
        let report = check_off_road(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.sand.speed_m_s > 4.0, "{report:?}");
    }

    #[test]
    fn each_kind_of_car_drives_its_own_way() {
        let report = check_car_kinds(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.drives.len(), 4, "{report:?}");
    }

    #[test]
    fn an_electric_car_is_charged_at_a_street_light_on_avian() {
        let report = check_charging(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.speed_m_s > 8.0, "{report:?}");
    }

    #[test]
    fn panels_go_up_hold_one_another_and_break_on_avian() {
        let report = check_carpentry(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.climbed_m > 0.8, "{report:?}");
    }

    #[test]
    fn a_sandcastle_is_built_trodden_down_and_taken_by_the_sea_on_avian() {
        let report = check_sandcastle(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.castles.finished, 1, "{report:?}");
    }

    #[test]
    fn a_board_throws_a_player_into_the_pool() {
        let report = check_diving(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.highest_m > 0.8 && report.points > 3.0, "{report:?}");
    }

    #[test]
    fn hair_is_cut_and_clothes_are_tried_on() {
        let report = check_fitting(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.cut_cents > report.top_cents, "{report:?}");
    }

    #[test]
    fn a_car_is_driven_through_a_car_wash() {
        let report = check_car_wash(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.cost_cents > 0, "{report:?}");
    }

    #[test]
    fn a_playground_is_played_on() {
        let report = check_playground(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.slid_s > 0.5, "{report:?}");
    }

    #[test]
    fn a_player_sits_in_a_tree_and_comes_down_both_ways() {
        let report = check_treetops(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.sat_m > 2.0, "{report:?}");
    }

    #[test]
    fn flowers_are_picked_before_a_house_and_given_away() {
        let report = check_flowers(Box::new(AvianPhysics::new())).unwrap();
        assert_eq!((report.picked, report.given), (2, 1), "{report:?}");
    }

    #[test]
    fn oranges_are_picked_in_winter_and_run_out() {
        let report = check_orchard(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.picked.picked, 3, "{report:?}");
    }

    #[test]
    fn parking_at_a_meter_is_paid_for_on_avian() {
        let report = check_meters(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.left_cents, [6_500, 9_800], "{report:?}");
    }

    #[test]
    fn coins_go_into_fountains_on_avian() {
        let report = check_wishes(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.wishes.sunk, 4, "{report:?}");
    }

    #[test]
    fn sand_is_dug_sooner_than_clay_and_rock_stops_a_spade_on_avian() {
        let report = check_ground_below(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.sand > report.clay, "{report:?}");
    }

    #[test]
    fn holes_are_dug_and_the_sea_fills_them_on_avian() {
        check_dig(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn anything_in_play_is_looked_at_and_changed() {
        let report = check_inspect(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(
            report.seen.len() >= 5 && report.refused.contains("moderator"),
            "{report:?}"
        );
    }

    #[test]
    fn a_jet_takes_off_and_lands_on_its_wheels_and_on_its_belly() {
        let report = check_jet(|| Box::new(AvianPhysics::new())).unwrap();
        assert!((30.0..800.0).contains(&report.slid_m), "{report:?}");
    }

    #[test]
    fn townspeople_work_a_crane_and_a_forklift() {
        let report = check_machine_workers(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.crane_m > 7.0, "{report:?}");
        assert!(report.moved_m > 2.5, "{report:?}");
        assert!(
            report.lifted >= 3 && report.lifted - report.set_down <= 1,
            "{report:?}"
        );
    }

    #[test]
    fn whoever_leaves_in_the_middle_of_work_can_go_on_with_it() {
        let report = check_left_at_work(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.lifted && report.boxes > 0, "{report:?}");
    }

    #[test]
    fn two_players_lift_carry_and_dig_with_machines() {
        let report = check_machines(Box::new(AvianPhysics::new())).unwrap();
        let (high_m, far_m) = report.bricks.unwrap();
        assert!(high_m > 0.8 && far_m > 8.0, "{report:?}");
        assert!(report.wandered_m.unwrap() < 0.25, "{report:?}");
        let (high_m, far_m) = report.pipes.unwrap();
        assert!(high_m > 1.0 && far_m > 2.0, "{report:?}");
    }

    #[test]
    fn a_heavy_helicopter_carries_a_car_through_the_air() {
        let report = check_heavy_helicopter(|| Box::new(AvianPhysics::new())).unwrap();
        let (high_m, far_m) = report.carried.unwrap();
        assert!(high_m > 15.0 && far_m > 100.0, "{report:?}");
    }

    #[test]
    fn a_seaplane_takes_off_from_the_sea_and_lands_on_it_on_avian() {
        let report = check_seaplane(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.landed_at_m_s > 10.0, "{report:?}");
    }

    #[test]
    fn a_skateboard_is_ridden_and_carried_with_avian() {
        check_skateboard(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn someone_sits_down_to_rest_on_avian() {
        check_bench(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_car_runs_dry_and_goes_better_with_better_parts_on_avian() {
        check_garage(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_shot_puts_a_street_lamp_out_on_avian() {
        check_lamp_shot(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_shot_breaks_a_shop_window_on_avian() {
        check_window_shot(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn spikes_let_a_cars_tyres_down_on_avian() {
        let report = check_spikes(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.mended_m_s > report.flat_m_s, "{report:?}");
    }

    #[test]
    fn a_garage_opens_and_holds_until_it_does_on_avian() {
        let report = check_fixtures(|| Box::new(AvianPhysics::new())).unwrap();
        println!("{report:?}");
    }

    #[test]
    fn homes_are_visited_and_broken_into_on_avian() {
        let report = check_visits(|| Box::new(AvianPhysics::new())).unwrap();
        println!("{report:?}");
    }

    #[test]
    fn a_house_is_bought_used_and_sold_on_avian() {
        check_home(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_house_on_a_hillside_is_gone_through_on_avian() {
        let report = check_indoors(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.climbed_m > 2.0, "{report:?}");
    }

    #[test]
    fn blows_are_answered_blocked_and_mended_on_avian() {
        let report = check_strike(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.landed >= 3 && report.blocked >= 1, "{report:?}");
        assert!(report.health_left > 0.0, "{report:?}");
        assert_eq!(report.landed_when_off, 0, "{report:?}");
    }

    #[test]
    fn wild_trees_stop_people_and_scrub_slows_them_on_avian() {
        let report = check_thicket(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.trees_and_scrub.0 >= 1, "{report:?}");
    }

    #[test]
    fn animals_are_solid_flee_and_get_up_after_a_car_has_hit_them_on_avian() {
        let report = check_animals(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.solid >= 1, "{report:?}");
        assert!(report.dog_rounded >= 1, "{report:?}");
    }

    #[test]
    fn pushing_people_brings_a_warning_an_officer_and_a_penalty_on_avian() {
        let report = check_law(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.pushes_until_sought >= 2, "{report:?}");
        assert!(report.officer_set_out_m > 40.0, "{report:?}");
        assert!(report.officer_arrival_s > 5.0, "{report:?}");
        assert!(report.penalty_cents >= 20_000, "{report:?}");
        assert_eq!(report.searches_with_law_off, 0, "{report:?}");
        assert_eq!(report.lost, 1, "{report:?}");
    }

    #[test]
    fn the_submersible_dives_rests_on_the_floor_and_comes_up_on_avian() {
        let report = check_sub(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.deepest_m > 4.0, "{report:?}");
        assert!(report.least_clearance_m > 0.1, "{report:?}");
        assert!(report.speed_m_s > 1.2, "{report:?}");
    }

    #[test]
    fn an_earthquake_throws_people_down_and_brings_walls_down_on_avian() {
        let report = check_quake(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.great_peak_m_s > 2.0, "{report:?}");
        assert_eq!(
            report.buildings_shaken_and_damaged.0, report.buildings_shaken_and_damaged.1,
            "{report:?}"
        );
        assert!(report.sections_saved >= 2, "{report:?}");
        assert!(
            report.people_fell >= 1 && report.moderate_ran >= 1,
            "{report:?}"
        );
    }

    #[test]
    fn many_pets_come_along_are_seen_to_and_are_kept_on_avian() {
        let report = check_pets(&|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!((report.walked, report.kept), (5, 4), "{report:?}");
    }

    #[test]
    fn the_dog_follows_sits_stays_waits_rides_and_cowers_on_avian() {
        let report = check_pet(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.followed_m > 30.0, "{report:?}");
        assert!(report.moved_while_staying_m < 0.01, "{report:?}");
        assert!(report.deepest_water_m < 0.36, "{report:?}");
        assert!(report.rode_m > 20.0, "{report:?}");
    }

    #[test]
    fn an_angler_casts_lands_loses_and_reels_in_on_avian() {
        let report = check_fishing(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!((report.casts, report.missed), (3, 1), "{report:?}");
        assert!(
            report.depth_m >= 0.5 && report.length_cm >= 15.0,
            "{report:?}"
        );
    }

    #[test]
    fn a_motorcycle_shoves_a_crate_aside_and_rides_on_on_avian() {
        let report = check_shove(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.shoved >= 1, "{report:?}");
        assert!(report.health > 0.99, "{report:?}");
    }

    #[test]
    fn a_rider_pedals_sprints_tires_and_coasts_on_avian() {
        let report = check_cycle(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.sprint_m_s > report.ease_m_s * 1.4, "{report:?}");
        assert!(report.spent_m_s < report.sprint_m_s, "{report:?}");
        assert!(report.coast_m_s > report.ease_m_s, "{report:?}");
    }

    #[test]
    fn a_car_run_into_in_traffic_stops_or_is_a_wreck_on_avian() {
        let report = check_collide(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.closing_m_s >= 1.5, "{report:?}");
        assert!(report.moved_while_stopped_m < 0.05, "{report:?}");
    }

    #[test]
    fn drivers_pass_someone_slow_when_nobody_comes() {
        let report = check_pass(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.passed >= 1, "{report:?}");
    }

    #[test]
    fn riders_in_traffic_fall_off_and_ride_on_on_avian() {
        let report = check_riders(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.most.0 >= 1 && report.most.1 >= 2, "{report:?}");
        assert!(report.off_s > 4.0, "{report:?}");
    }

    #[test]
    fn traffic_goes_round_a_roundabout_on_avian() {
        let report = check_roundabout(Box::new(AvianPhysics::new()), 18.0).unwrap();
        assert!(report.gave_way >= 2, "{report:?}");
    }

    #[test]
    fn a_street_falls_to_its_gutter_and_has_a_hole_on_avian() {
        let report = check_rough_street(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.traffic.0 >= 2, "{report:?}");
    }

    #[test]
    fn a_driver_goes_round_someone_standing_in_the_road_on_avian() {
        let report = check_round(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.rounded >= 1, "{report:?}");
        assert!(report.nearest_m >= 1.5, "{report:?}");
        assert!(report.moved_m <= 0.3, "{report:?}");
        assert!(report.parked_rounded >= 3, "{report:?}");
        assert!(report.parked_waited < report.parked_rounded, "{report:?}");
    }

    #[test]
    fn a_walker_comes_up_against_people_on_avian() {
        let report = check_solid(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.nearest_m > 0.5, "{report:?}");
        assert!(report.nearest_through_m < 0.3, "{report:?}");
    }

    #[test]
    fn a_surfer_catches_a_wave_and_rides_it_in_on_avian() {
        let report = check_surf(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.ride_m > report.came_off_after_m, "{report:?}");
        assert!(report.tallest_face_m > 0.5, "{report:?}");
    }

    #[test]
    fn eight_players_share_a_session_over_a_poor_link_on_avian() {
        let report = check_together(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.players, 8, "{report:?}");
        assert!(report.bytes_per_second < 64_000.0, "{report:?}");
        assert!(report.largest_step_m < 0.5, "{report:?}");
    }

    #[test]
    fn players_walk_and_talk_over_poor_lines() {
        let reports = check_poor_lines(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(reports.len(), 4, "{reports:?}");
    }

    #[test]
    fn voices_carry_over_the_edge_between_servers_on_avian() {
        let report = check_voice_across(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.heard_after_s < 0.8, "{report:?}");
    }

    #[test]
    fn players_hear_who_speaks_nearby_on_avian() {
        let report = check_voice(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.heard_after_s < 0.6, "{report:?}");
    }

    #[test]
    fn a_push_lands_on_whom_the_pusher_saw_on_avian() {
        let report = check_rewind(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.landed > 0, "{report:?}");
    }

    #[test]
    fn a_start_and_a_save_stand_on_the_deck_on_avian() {
        let report = check_deck(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.on_m > report.under_m + 5.0, "{report:?}");
    }

    #[test]
    fn a_player_rides_the_big_wheel_on_avian() {
        let report = check_wheel(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.highest_m > 22.0, "{report:?}");
    }

    #[test]
    fn a_landmark_stands_in_place_of_the_block_and_is_solid_on_avian() {
        let report = check_landmark(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.held_off_m.is_some(), "{report:?}");
    }

    #[test]
    fn a_player_rides_a_roller_coaster_on_avian() {
        let report = check_train(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.highest_m > 11.0, "{report:?}");
    }

    #[test]
    fn a_player_rides_a_carousel_on_avian() {
        let report = check_carousel(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.carried_m > 1.0, "{report:?}");
        assert!(report.rose_m > 0.3, "{report:?}");
    }

    #[test]
    fn a_power_cut_stops_the_wheel_and_the_lights_on_avian() {
        let report = check_blackout(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.took_turns > 0, "{report:?}");
    }

    #[test]
    fn whatever_a_player_moves_in_answers_at_once_on_avian() {
        let report = check_craft_lead(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.legs.len(), 7, "{report:?}");
    }

    #[test]
    fn a_driver_sees_their_own_steering_at_once_on_avian() {
        let report = check_drive_lead(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.answered_after_s < report.went_after_s, "{report:?}");
    }

    #[test]
    fn a_swimmer_sees_their_own_stroke_at_once_on_avian() {
        let report = check_swim_lead(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.swum_m > 0.0, "{report:?}");
    }

    #[test]
    fn traffic_minds_the_junctions_on_avian() {
        let report = check_junctions(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.crossed > 0, "{report:?}");
    }

    #[test]
    fn a_diver_a_surfer_and_a_swinger_see_their_own_moves_at_once() {
        let report = check_body_lead(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.swing.is_some(), "{report:?}");
    }

    #[test]
    fn people_drink_at_a_fountain_and_buy_from_a_machine() {
        let report = check_refresh(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.refreshed > report.winded, "{report:?}");
    }

    #[test]
    fn a_boat_is_taken_off_its_berth_and_goes_back() {
        let report = check_berth(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.went_m > 15.0, "{report:?}");
    }

    #[test]
    fn a_player_runs_two_laps_among_others() {
        let report = check_laps(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.runners > 0, "{report:?}");
    }

    #[test]
    fn a_player_plays_a_hole_of_golf() {
        let report = check_golf(|| Box::new(AvianPhysics::new())).unwrap();
        assert!((1..=8).contains(&report.strokes), "{report:?}");
    }

    #[test]
    fn a_player_plays_tennis_and_shoots_hoops() {
        let report = check_sport(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.struck.0 > report.struck.1, "{report:?}");
    }

    #[test]
    fn a_player_joins_a_game_of_volleyball_and_plays_the_ball() {
        let report = check_volley(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.by_player >= 3, "{report:?}");
    }

    #[test]
    fn a_bucket_of_water_puts_out_a_fire() {
        let report = check_bucket(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.put_out > 0, "{report:?}");
    }

    #[test]
    fn a_helicopter_flies_lands_and_breaks_its_rotor_on_a_wall() {
        let report = check_helicopter(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(
            report.pilot_hurt.is_some_and(|hurt| hurt > 0.0),
            "{report:?}"
        );
    }

    #[test]
    fn a_dinghy_sails_by_the_wind_on_avian() {
        let report = check_sail(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.across_m_s > report.in_irons_m_s, "{report:?}");
    }

    #[test]
    fn a_paddleboard_is_paddled_and_turned_on_avian() {
        let report = check_paddleboard(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.speed_m_s > 1.0, "{report:?}");
    }

    #[test]
    fn a_windsurfing_board_goes_with_the_wind_on_avian() {
        let report = check_windsurfer(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.across_m_s > 2.0, "{report:?}");
    }

    #[test]
    fn a_food_truck_sells_and_is_solid_on_avian() {
        let report = check_truck(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.browsing > 0 && report.paid_cents > 0, "{report:?}");
    }

    #[test]
    fn a_jet_ski_turns_by_its_jet_on_avian() {
        let report = check_jet_ski(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.speed_m_s > 15.0, "{report:?}");
    }

    #[test]
    fn walls_stop_a_jetpack_and_wreck_an_aeroplane() {
        let report = check_walls(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.pilot_hurt > 0.0 && report.slid_m > 3.0, "{report:?}");
    }

    #[test]
    fn a_parked_car_is_shoved_by_one_and_another_is_driven_off() {
        let report = check_kerb(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.hit_at_m_s > 1.0, "{report:?}");
    }

    #[test]
    fn a_car_brings_a_street_light_down_on_avian() {
        let report = check_lamp(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.went_on_at_m_s > 1.0, "{report:?}");
    }

    #[test]
    fn two_share_what_burns_falls_and_runs_over() {
        let report =
            ow_runtime::play::check::check_newest_together(|| Box::new(AvianPhysics::new()))
                .unwrap();
        assert!(report.rode_down_m.is_some_and(|m| m > 1.0), "{report:?}");
    }

    #[test]
    fn a_part_of_a_bridge_falls_with_who_is_on_it() {
        let report = check_broken_bridge(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.rode_down_m.is_some_and(|m| m > 1.0), "{report:?}");
    }

    #[test]
    fn motorcycles_boats_and_aircraft_burn_too() {
        let report = check_craft_fire(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.mended_cents > 0, "{report:?}");
    }

    #[test]
    fn police_and_an_ambulance_crew_put_up_tape() {
        let report = check_scenes(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.police_lengths > 0, "{report:?}");
    }

    #[test]
    fn cars_burn_and_a_crew_closes_the_street_and_puts_one_out() {
        let report = check_car_fire(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.lengths >= 8, "{report:?}");
    }

    #[test]
    fn a_car_goes_up_a_garage_and_the_wall_holds_it() {
        let report = check_car_ramps(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.driven.is_some(), "{report:?}");
    }

    #[test]
    fn a_car_and_traffic_go_over_a_bridge_and_under_it() {
        let report = check_bridge(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.driven_at_m.is_some(), "{report:?}");
    }

    #[test]
    fn a_car_on_the_pavement_knocks_things_down() {
        let down = check_street_things(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(down >= 2, "{down}");
    }

    #[test]
    fn mail_is_brought_from_house_to_house_on_avian() {
        let report = check_mail(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.houses >= 2, "{report:?}");
    }

    #[test]
    fn trouble_in_the_streets_comes_and_goes_on_avian() {
        let report = check_street_trouble(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.let_go >= 4 && report.chasing >= 1, "{report:?}");
    }

    #[test]
    fn stunts_are_measured_and_kept_on_avian() {
        check_stunts(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn what_nobody_planned_happens_on_avian() {
        let report = check_surprises(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.down_m > 1.2, "{report:?}");
    }

    #[test]
    fn days_that_are_not_like_others_are_kept_on_avian() {
        let report = check_occasions(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.reward_cents > 0, "{report:?}");
    }

    #[test]
    fn a_yard_sale_sells_and_its_table_is_solid_on_avian() {
        let report = check_yard_sale(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.stopped_m > 1.2, "{report:?}");
    }

    #[test]
    fn an_ice_cream_truck_stops_for_who_waits_on_avian() {
        let report = check_ice_cream(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.sold == 1, "{report:?}");
    }

    #[test]
    fn a_garbage_truck_empties_the_bins_of_a_street() {
        let report = check_collection(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.houses >= 7, "{report:?}");
    }

    #[test]
    fn a_player_rides_a_bus_on_avian() {
        let report = check_bus(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.rode_m > 80.0, "{report:?}");
    }

    #[test]
    fn a_bus_of_its_line_comes_on_avian() {
        let report = check_bus_line(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.waited_s < 180.0, "{report:?}");
    }

    #[test]
    fn drivers_park_at_the_kerb_and_drive_off_on_avian() {
        let report = check_parking(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.parked > 0 && report.left > 0, "{report:?}");
    }

    #[test]
    fn drivers_turn_right_on_red_on_avian() {
        let report = check_manners(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.right_on_red > 0, "{report:?}");
    }

    #[test]
    fn a_tram_takes_a_player_to_the_next_stop_on_avian() {
        let report = check_tram(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.rode_m > 200.0, "{report:?}");
    }

    #[test]
    fn a_player_drives_a_tram() {
        let (top_speed_m_s, _) = check_tram_driver(Box::new(AvianPhysics::new())).unwrap();
        assert!(top_speed_m_s > 3.0, "{top_speed_m_s}");
    }

    #[test]
    fn a_train_is_ridden_and_driven() {
        let report = check_railway(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.rode_m > 300.0 && report.drove_m > 90.0, "{report:?}");
    }

    #[test]
    fn a_car_brings_down_a_power_pole_on_avian() {
        check_power_pole(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn one_quarter_is_without_power_and_the_next_is_not_on_avian() {
        let report = check_quarters(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.paid_cents > 0, "{report:?}");
    }

    #[test]
    fn things_are_held_thrown_and_fired_on_avian() {
        check_equipment(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_car_goes_through_a_fence_on_avian() {
        let report = check_fence(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.went_on_at_m_s > 1.0, "{report:?}");
    }

    #[test]
    fn a_wall_breaks_and_a_guard_rail_holds_on_avian() {
        let report = check_garden_wall(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.down >= 1, "{report:?}");
    }

    #[test]
    fn a_player_hears_what_happens_on_avian() {
        let report = check_sound(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.told >= 3, "{report:?}");
    }

    #[test]
    fn people_cross_with_care_on_avian() {
        let report = check_crossing(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.people.crossed > 0, "{report:?}");
    }

    #[test]
    fn the_tide_leaves_a_swimmer_on_the_sand_and_lowers_the_boat() {
        let report = check_tide(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.boat_fell_m > 2.0, "{report:?}");
        assert!(
            report.dock_fell_m.is_some_and(|fell_m| fell_m > 2.0),
            "{report:?}"
        );
    }

    #[test]
    fn a_boat_and_a_swimmer_ride_the_waves_on_avian() {
        let report = check_waves(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.boat_rose_m > 0.0, "{report:?}");
    }

    #[test]
    fn two_servers_share_one_street_on_avian() {
        let report = check_shared(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.crossings >= 1, "{report:?}");
        assert!(report.car_apart_m < 5.0, "{report:?}");
    }

    #[test]
    fn a_player_walks_and_drives_between_two_servers_on_avian() {
        let report = check_handover(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.handovers, 4, "{report:?}");
        assert_eq!(report.driven_handovers, 2, "{report:?}");
        assert!(report.speed_kept > 0.8, "{report:?}");
        assert!(report.clocks_apart_s < 2.0, "{report:?}");
        assert_eq!(report.ridden_handovers, 1, "{report:?}");
        assert!(report.ridden_speed_kept > 0.8, "{report:?}");
        assert_eq!(report.flown_handovers, 1, "{report:?}");
        assert!(report.flown_speed_kept > 0.8, "{report:?}");
        assert!(report.flown_above_m > 40.0, "{report:?}");
    }

    #[test]
    fn a_hundred_players_share_a_place_on_avian() {
        // The server's ticks are timed by this test's clock while the
        // crowd walks; the check itself reads none.
        let began = std::time::Instant::now();
        let report = check_crowd_timed(
            || Box::new(AvianPhysics::new()),
            Box::new(move || began.elapsed().as_secs_f64()),
        )
        .unwrap();
        assert_eq!(report.players, CROWD, "{report:?}");
        assert_eq!(report.fewest_shown, CROWD - 1, "{report:?}");
        assert!(report.bytes_per_second.1 < 72_000.0, "{report:?}");
        assert!(report.nearest_apart_m < 2.5, "{report:?}");
        // An optimised build must keep up: a tick of a hundred players
        // inside the sixtieth of a second it stands for. An unoptimised
        // one is not held to it.
        if !cfg!(debug_assertions) {
            assert!(
                report
                    .server_tick_s
                    .is_some_and(|(mean_s, _)| mean_s < 1.0 / 60.0),
                "{report:?}"
            );
        }
    }

    #[test]
    fn a_world_goes_on_when_its_server_is_started_again() {
        let physics = || -> Box<dyn PhysicsPort> { Box::new(AvianPhysics::new()) };
        let report = ow_runtime::play::check::check_lasting(physics).unwrap();
        assert!(report.dog_within_m < 6.0, "{report:?}");
    }

    #[test]
    fn a_player_goes_through_the_storm_drains_on_avian() {
        let report = ow_runtime::play::check::check_drains(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.walked_m > 20.0, "{report:?}");
    }

    #[test]
    fn a_player_clears_a_blocked_sewer_on_avian() {
        let report = ow_runtime::play::check::check_sewers(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.rats > 0, "{report:?}");
    }

    #[test]
    fn a_player_joins_in_the_yoga_on_avian() {
        let report =
            ow_runtime::play::check::check_exercise(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.moves >= 5, "{report:?}");
    }

    #[test]
    fn a_player_sleeps_in_a_tent_on_avian() {
        ow_runtime::play::check::check_camp(Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn a_driver_who_comes_the_wrong_way_turns_round_on_avian() {
        let report = ow_runtime::play::check::check_astray(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.stopped_m > 4.0, "{report:?}");
    }

    #[test]
    fn an_officer_holds_a_player_on_avian() {
        let report = ow_runtime::play::check::check_held(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.got_m < 0.6, "{report:?}");
    }

    #[test]
    fn balloons_lift_a_car_and_a_thruster_pushes_it_on_avian() {
        let report = ow_runtime::play::check::check_lifters(|| Box::new(AvianPhysics::new()))
            .unwrap()
            .unwrap();
        assert!(report.lifted_m > 5.0 && report.pushed_m > 5.0, "{report:?}");
    }

    #[test]
    fn a_waterspout_throws_and_dies_on_land_on_avian() {
        let report =
            ow_runtime::play::check::check_waterspouts(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.threw_up_m > 1.5, "{report:?}");
    }

    #[test]
    fn a_waterspout_throws_a_helicopter_about_on_avian() {
        let physics = Box::new(AvianPhysics::new());
        let thrown = ow_runtime::play::check::check_waterspout_helicopter(physics).unwrap();
        assert!(thrown.fastest_m_s > 11.0, "{thrown:?}");
    }

    #[test]
    fn a_dust_devil_throws_things_on_avian() {
        let report = ow_runtime::play::check::check_whirls(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.threw_up_m > 0.1, "{report:?}");
    }

    #[test]
    fn a_friend_rides_along_on_avian() {
        let physics = || -> Box<dyn PhysicsPort> { Box::new(AvianPhysics::new()) };
        let report = ow_runtime::play::check::check_passengers(physics).unwrap();
        assert!(report.driven_m > 25.0, "{report:?}");
    }

    #[test]
    fn friends_do_a_mission_together_on_avian() {
        let physics = || -> Box<dyn PhysicsPort> { Box::new(AvianPhysics::new()) };
        let report = ow_runtime::play::check::check_mission_together(physics).unwrap();
        assert_eq!(report.paid_cents, [2_000; 2], "{report:?}");
    }

    #[test]
    fn somebody_is_brought_home_or_is_frightened_away_on_avian() {
        use ow_runtime::play::check::{MISSION_ESCORT, check_mission_escort};
        for ending in MISSION_ESCORT {
            check_mission_escort(|| Box::new(AvianPhysics::new()), ending).expect(ending);
        }
    }

    #[test]
    fn nothing_counts_where_a_player_practises_on_avian() {
        use ow_runtime::play::check::check_practice;
        let report = check_practice(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.back_within_m < 3.0, "{report:?}");
    }

    #[test]
    fn what_is_not_theirs_is_taken_back_from_bag_and_boot_on_avian() {
        use ow_runtime::play::check::check_look_through;
        let report = check_look_through(Box::new(AvianPhysics::new())).unwrap();
        assert!(report.penalty_cents > 18_000, "{report:?}");
    }

    #[test]
    fn the_badly_hurt_choose_how_they_go_on_on_avian() {
        use ow_runtime::play::check::check_ways_on;
        check_ways_on(|| Box::new(AvianPhysics::new())).unwrap();
    }

    #[test]
    fn every_kind_of_goal_is_done_on_avian() {
        use ow_runtime::play::check::{MISSION_DEEDS, check_mission_deeds};
        std::thread::scope(|threads| {
            for ending in MISSION_DEEDS {
                threads.spawn(move || {
                    check_mission_deeds(|| Box::new(AvianPhysics::new()), ending).expect(ending);
                });
            }
        });
    }

    #[test]
    fn eight_see_to_an_emergency_together_on_avian() {
        let physics = || -> Box<dyn PhysicsPort> { Box::new(AvianPhysics::new()) };
        let report = ow_runtime::play::check::check_mission_for_eight(physics).unwrap();
        assert!(report.tasks >= 8, "{report:?}");
    }

    #[test]
    fn friends_share_things_orders_and_trouble_on_avian() {
        let physics = || -> Box<dyn PhysicsPort> { Box::new(AvianPhysics::new()) };
        let report = ow_runtime::play::check::check_friends_share(physics).unwrap();
        assert!(report.orders >= 3, "{report:?}");
    }

    #[test]
    fn friends_come_by_invitation_and_find_each_other_on_avian() {
        let physics = || -> Box<dyn PhysicsPort> { Box::new(AvianPhysics::new()) };
        let report = ow_runtime::play::check::check_friends(physics).unwrap();
        assert!(
            report.started_within_m < 12.0 && report.cab_within_m < 12.0,
            "{report:?}"
        );
    }

    #[test]
    fn order_is_kept_among_strangers_on_avian() {
        let report =
            ow_runtime::play::check::check_order(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(report.lost_share > report.lost_safe_share, "{report:?}");
    }

    #[test]
    fn players_join_talk_leave_and_come_back_on_avian() {
        let report = check_session(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.second_name, "Ada 2", "{report:?}");
        assert!(report.back_within_m < 1.0, "{report:?}");
    }

    #[test]
    fn a_storm_surge_floats_someone_off_the_beach_on_avian() {
        let report = check_surge(|| Box::new(AvianPhysics::new())).unwrap();
        assert!(
            report.afloat_for_s > 6.0 && report.people_ran >= 1,
            "{report:?}"
        );
        assert!(report.moved_m < 2.0, "{report:?}");
    }

    #[test]
    fn a_day_passes_with_weather_people_and_traffic_on_avian() {
        let report = check_day(|| Box::new(AvianPhysics::new())).unwrap();
        assert_eq!(report.hours.len(), 24);
        assert!(report.weather.len() >= 3, "{report:?}");
        assert!(
            report.people_in_storm_and_clear.0 < report.people_in_storm_and_clear.1,
            "{report:?}"
        );
        assert!(
            report.cars_most_and_night.0 > report.cars_most_and_night.1,
            "{report:?}"
        );
    }

    #[test]
    fn moving_the_origin_leaves_bodies_where_they_are_in_the_world() {
        let mut physics = AvianPhysics::new();
        let at = DVec3::new(-2_503_000.0, -4_660_000.0, 3_551_000.0);
        physics.set_origin(at);
        let body = physics
            .create_body(BodyDesc::new(
                BodyKind::Static,
                Transform::from_translation(at + DVec3::new(5.0, 0.0, 0.0)),
            ))
            .unwrap();
        physics
            .add_collider(
                body,
                ColliderDesc::new(Shape::Cuboid {
                    half_extents_m: Vec3::splat(1.0),
                }),
            )
            .unwrap();
        physics.step(1.0 / 60.0);
        physics.set_origin(at + DVec3::new(2_000.0, 0.0, 0.0));
        let ray = |physics: &AvianPhysics| {
            physics
                .raycast(
                    at + DVec3::new(5.0, 10.0, 0.0),
                    Vec3::new(0.0, -1.0, 0.0),
                    50.0,
                    None,
                )
                .unwrap()
        };
        // A ray asked straight after the move, before any step, still finds it.
        assert!((ray(&physics).distance_m - 9.0).abs() < 0.01);
        physics.step(1.0 / 60.0);
        let state = physics.body_state(body).unwrap();
        assert!(
            state
                .transform
                .translation
                .approx_eq(at + DVec3::new(5.0, 0.0, 0.0), 1e-3)
        );
        assert!((ray(&physics).distance_m - 9.0).abs() < 0.01);
    }

    #[test]
    fn bad_shapes_are_refused() {
        let mut physics = AvianPhysics::new();
        let body = physics
            .create_body(BodyDesc::new(BodyKind::Static, Transform::default()))
            .unwrap();
        let bad = [
            Shape::Sphere { radius_m: 0.0 },
            Shape::Cuboid {
                half_extents_m: Vec3::new(1.0, f32::NAN, 1.0),
            },
            Shape::TriangleMesh {
                vertices: vec![[0.0; 3]; 3],
                indices: vec![0, 1, 7],
            },
            Shape::TriangleMesh {
                vertices: vec![[0.0; 3]; 3],
                indices: vec![0, 1],
            },
        ];
        for shape in bad {
            assert!(
                physics
                    .add_collider(body, ColliderDesc::new(shape))
                    .is_err()
            );
        }
    }

    #[test]
    fn a_player_is_taken_up_a_drop_tower_and_dropped() {
        let report = check_drop_tower(|| Box::new(AvianPhysics::new())).unwrap();
        println!("{report:?}");
        assert!((16.0..17.0).contains(&report.highest_m), "{report:?}");
        assert!((11.0..17.0).contains(&report.falls_m_s), "{report:?}");
    }

    #[test]
    fn a_car_brings_a_shelter_down() {
        let report = check_broken_landmark(|| Box::new(AvianPhysics::new())).unwrap();
        println!("{report:?}");
        assert!(report.kept_m_s > 3.0, "{report:?}");
    }

    #[test]
    fn a_jet_ski_breaks_a_weak_pile_and_not_a_strong_one() {
        let report = check_pile(|| Box::new(AvianPhysics::new())).unwrap();
        println!("{report:?}");
    }
}
