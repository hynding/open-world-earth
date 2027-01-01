//! What happens where bodies touch: how their surfaces grip and bounce, which pairs pass
//! through each other, and who began to touch whom.

use crate::shapes::{Form, Part, Skin};
use ow_port_physics::{BodyId, ContactEvent, Surfaces};
use oxijolt::{
    ContactCandidate, ContactListener, ContactManifold, ContactSettings, SubShapeId,
    SubShapeIdPair, ValidateResult,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// The surfaces of one body.
struct Coat {
    /// The body's shape with a child for each collider, when there is more than one.
    parts: Option<Arc<oxijolt::Shape>>,
    /// Each collider's identifier and surface.
    skins: Vec<(u64, Skin)>,
}

impl Coat {
    /// The collider a part of the body's shape belongs to.
    fn at(&self, place: SubShapeId) -> Option<(u64, Skin)> {
        let index = match &self.parts {
            Some(parts) => parts.compound_sub_shape(place)?.index as usize,
            None => 0,
        };
        self.skins.get(index).copied()
    }
}

/// What is known of the bodies while Jolt collides them.
#[derive(Default)]
struct Known {
    surfaces: Surfaces,
    /// By the index of Jolt's body.
    coats: Vec<Option<Coat>>,
    /// The bodies that are joined, by the port's identifiers, the lower first.
    joined: BTreeSet<(u64, u64)>,
}

impl Known {
    fn at(&self, body: oxijolt::BodyId, place: SubShapeId) -> Option<(u64, Skin)> {
        self.coats.get(body.index() as usize)?.as_ref()?.at(place)
    }
}

fn in_order(a: u64, b: u64) -> (u64, u64) {
    (a.min(b), a.max(b))
}

/// Answers Jolt's questions about contacts.
#[derive(Default)]
pub struct Touch(RwLock<Known>);

impl Touch {
    fn read(&self) -> RwLockReadGuard<'_, Known> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Known> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// The surface at a place on a body.
    pub fn skin(&self, body: oxijolt::BodyId, place: SubShapeId) -> Option<Skin> {
        self.read().at(body, place).map(|(_, skin)| skin)
    }

    pub fn set_surfaces(&self, surfaces: Surfaces) {
        self.write().surfaces = surfaces;
    }

    /// Remembers the surfaces of a body Jolt has.
    pub fn dress(&self, body: oxijolt::BodyId, form: &Form, parts: &[Part]) {
        let coat = Coat {
            parts: form.parts.clone(),
            skins: parts.iter().map(|part| (part.id, part.skin)).collect(),
        };
        let index = body.index() as usize;
        let coats = &mut self.write().coats;
        if coats.len() <= index {
            coats.resize_with(index + 1, || None);
        }
        if let Some(held) = coats.get_mut(index) {
            *held = Some(coat);
        }
    }

    pub fn undress(&self, body: oxijolt::BodyId) {
        if let Some(held) = self.write().coats.get_mut(body.index() as usize) {
            *held = None;
        }
    }

    /// Says which bodies pass through each other because they are joined.
    pub fn set_joined(&self, pairs: impl Iterator<Item = (u64, u64)>) {
        self.write().joined = pairs.map(|(a, b)| in_order(a, b)).collect();
    }

    fn settle(&self, manifold: &ContactManifold, settings: &mut ContactSettings) {
        let known = self.read();
        let pair = manifold.pair;
        let (Some((_, one)), Some((_, other))) = (
            known.at(pair.body1, pair.sub_shape1),
            known.at(pair.body2, pair.sub_shape2),
        ) else {
            return;
        };
        let surfaces = &known.surfaces;
        let friction = Surfaces::between(
            surfaces.friction(one.friction),
            surfaces.friction(other.friction),
        );
        let restitution = Surfaces::between(
            surfaces.restitution(one.restitution),
            surfaces.restitution(other.restitution),
        );
        // Jolt refuses only what is out of bounds, and these are brought into them.
        let _ = settings.set_combined_friction(friction.min(oxijolt::limits::MAX_FRICTION));
        let _ = settings.set_combined_restitution(restitution);
        if one.sensor || other.sensor {
            let _ = settings.set_is_sensor(true);
        }
    }
}

impl ContactListener for Touch {
    fn contact_validate(&self, contact: &ContactCandidate) -> ValidateResult {
        let known = self.read();
        let [first, second] = contact.user_data;
        if known.joined.contains(&in_order(first, second)) {
            ValidateResult::RejectAllContactsForThisBodyPair
        } else {
            ValidateResult::AcceptAllContactsForThisBodyPair
        }
    }

    fn contact_added(&self, manifold: &ContactManifold, settings: &mut ContactSettings) {
        self.settle(manifold, settings);
    }

    fn contact_persisted(&self, manifold: &ContactManifold, settings: &mut ContactSettings) {
        self.settle(manifold, settings);
    }
}

/// Two colliders on two bodies: each body with its collider, by the port's identifiers.
type Pair = [(u64, u64); 2];

/// Two colliders that touch.
#[derive(Default)]
struct Touching {
    /// In how many places. Jolt counts every triangle of a mesh for itself.
    places: u32,
    /// The steps left in which they may be found touching again without that being news,
    /// counted once one of them is awake: Jolt drops the contacts of what falls asleep.
    asleep_for: Option<u8>,
}

/// How many steps two bodies have to be found touching again after they wake.
const WAKES_WITHIN_STEPS: u8 = 2;

/// Tells who began to touch whom from what Jolt says of every place where anything does.
#[derive(Default)]
pub struct Started {
    places: HashMap<SubShapeIdPair, Pair>,
    pairs: BTreeMap<Pair, Touching>,
    /// The pairs that fell asleep touching.
    asleep: BTreeSet<Pair>,
    owners: HashMap<oxijolt::BodyId, u64>,
}

impl Started {
    pub fn own(&mut self, held: oxijolt::BodyId, body: u64) {
        self.owners.insert(held, body);
    }

    pub fn disown(&mut self, held: oxijolt::BodyId) {
        self.owners.remove(&held);
    }

    /// The port's identifier of one of Jolt's bodies.
    pub fn owner(&self, held: oxijolt::BodyId) -> Option<BodyId> {
        self.owners.get(&held).copied().map(BodyId)
    }

    fn pair(&self, touch: &Touch, place: &SubShapeIdPair) -> Option<Pair> {
        let known = touch.read();
        let side =
            |held: oxijolt::BodyId, at| Some((*self.owners.get(&held)?, known.at(held, at)?.0));
        Some([
            side(place.body1, place.sub_shape1)?,
            side(place.body2, place.sub_shape2)?,
        ])
    }

    /// Takes what Jolt said of one step. `is_awake` says whether a body is, by the port's
    /// identifier.
    pub fn take(
        &mut self,
        events: Vec<oxijolt::ContactEvent>,
        touch: &Touch,
        is_awake: impl Fn(u64) -> bool,
        contacts: &mut Vec<ContactEvent>,
    ) {
        let mut begun: BTreeMap<Pair, f32> = BTreeMap::new();
        let mut gone = Vec::new();
        for event in events {
            match event {
                oxijolt::ContactEvent::Added {
                    manifold, estimate, ..
                } => {
                    let Some(pair) = self.pair(touch, &manifold.pair) else {
                        continue;
                    };
                    // A swept body can report one place twice in a step.
                    if self.places.insert(manifold.pair, pair).is_some() {
                        continue;
                    }
                    let touching = self.pairs.entry(pair).or_default();
                    touching.places += 1;
                    let is_news = touching.places == 1 && touching.asleep_for.is_none();
                    touching.asleep_for = None;
                    self.asleep.remove(&pair);
                    let impulse_ns: f32 =
                        estimate.map_or(0.0, |hit| hit.contact_impulses.iter().sum());
                    if is_news {
                        begun.insert(pair, impulse_ns);
                    } else if let Some(sum_ns) = begun.get_mut(&pair) {
                        *sum_ns += impulse_ns;
                    }
                }
                oxijolt::ContactEvent::Persisted { .. } => {}
                oxijolt::ContactEvent::Removed(place) => gone.push(place),
            }
        }
        for place in gone {
            let Some(pair) = self.places.remove(&place) else {
                continue;
            };
            let Some(touching) = self.pairs.get_mut(&pair) else {
                continue;
            };
            touching.places = touching.places.saturating_sub(1);
            if touching.places > 0 {
                continue;
            }
            if pair.iter().any(|(body, _)| is_awake(*body)) {
                self.pairs.remove(&pair);
            } else {
                touching.asleep_for = Some(WAKES_WITHIN_STEPS);
                self.asleep.insert(pair);
            }
        }
        let pairs = &mut self.pairs;
        self.asleep.retain(|pair| {
            if !pair.iter().any(|(body, _)| is_awake(*body)) {
                return true;
            }
            let left = pairs
                .get_mut(pair)
                .and_then(|touching| touching.asleep_for.as_mut());
            match left {
                Some(steps) if *steps > 1 => {
                    *steps -= 1;
                    true
                }
                _ => {
                    pairs.remove(pair);
                    false
                }
            }
        });
        contacts.extend(
            begun
                .into_iter()
                .map(|([(first, _), (second, _)], impulse_ns)| ContactEvent {
                    first: BodyId(first),
                    second: BodyId(second),
                    impulse_ns,
                }),
        );
    }
}
