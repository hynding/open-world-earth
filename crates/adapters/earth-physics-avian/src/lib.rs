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

    // Every check of play, as one test each: they are written once for all engines in the core.
    ow_runtime::play_checks!(Box::new(AvianPhysics::new()));

    #[test]
    fn avian_passes_the_physics_conformance_checks() {
        let mut physics = AvianPhysics::new();
        check_physics(&mut physics).into_result().unwrap();
    }
}
