//! Building the built layer: buildings, roads, trees and names.
//!
//! Map features are read once for the region, given heights from the
//! detailed ground, and then cut into a chain of tile levels. The finest
//! level holds everything; each coarser level holds fewer, simpler things,
//! because it is only drawn from further away.

mod avenues;
mod barriers;
mod camber;
mod campus_things;
mod car_parks;
mod clearance;
mod court_things;
mod courts;
pub mod creeks;
mod crossroads;
mod dips;
mod easing;
mod flags;
mod forks;
mod freeway_things;
mod gardens;
pub mod grading;
mod ground_things;
mod grounds;
mod halls;
pub mod harbours;
mod helipads;
mod hill_things;
mod malls;
mod measured;
mod medians;
mod named;
mod onto_piers;
mod open_roofs;
mod picnics;
mod place_signs;
mod places;
mod platforms;
mod purposes;
mod road_signs;
pub mod rocks;
mod roundabouts;
mod scenes;
mod shore_things;
mod styles;
mod trains;
mod trams;
mod trunks;
pub mod tunnels;
mod under_decks;
pub mod waters;
mod yard_things;
pub mod yards;

use crate::forgotten::{Cover, forgotten, outline};
use crate::region::Planted;
use crate::sources::overture::{Row, column};
use crate::sources::sentinel2::Mosaic;
use crate::sources::usgs::Heights;
use crate::survey::{Survey, Window};
use crate::wkb::{self, Position, Shape};
use earth_table_parquet::Value;
use measured::Found;
use ow_built::{
    Building, BuiltTile, Crossroads, DOOR_HEIGHT_M, FittingKind, GeoPoint, Hall, LEANS_MOST, Label,
    LabelKind, Place, Road, RoadKind, RoadPoint, Roof, Standing, Tree, room_places, signed_area_m2,
    stand_on_stilts,
};
use ow_economy::ShopKind;
use ow_geo::{GeoRect, TileId};
use ow_world::TilesetIndex;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::RangeInclusive;

/// The coarsest level of the built layer. A tile here is about 10 km across.
pub const COARSEST_LEVEL: u8 = 11;
/// The finest level of the built layer, the same as the terrain's.
pub const FINEST_LEVEL: u8 = 15;
/// The value written as `samples` in the built index. It sets the distance
/// at which each level takes over from the one above: with 17, the finest
/// level is drawn within about 4 km on a 1080-line screen at medium quality.
pub const INDEX_SAMPLES: u16 = 17;
/// The most tiles built and held in memory at one time, unless one row of
/// a level is longer.
const BAND_TILES: u32 = 2_048;
/// Metres in one degree of latitude.
const METRES_PER_DEGREE: f64 = 111_320.0;

/// Outlines are simplified so that no corner moves more than this, in metres.
const OUTLINE_TOLERANCE_M: f64 = 0.8;
/// Outlines smaller than this many square metres are left out.
const SMALLEST_BUILDING_M2: f64 = 8.0;
/// The height of one storey, in metres, for buildings that give storeys.
const STOREY_M: f32 = 3.2;
/// How far below the lowest ground at its corners a building's walls
/// start, in metres, so that no gap shows on a slope.
const FOUNDATION_M: f32 = 0.6;
/// Where the ground is no higher than this over a building's base, in metres, it is under all
/// its windows, and the tile says nothing of it.
const LEVEL_GROUND_M: f32 = 0.9;
/// The tallest roof rise given to a house whose data has none, in metres.
const HOUSE_ROOF_RISE_M: f32 = 2.4;
/// Houses up to this height, in metres, get a pitched roof.
const HOUSE_MAX_HEIGHT_M: f32 = 9.5;
/// Houses with outlines of up to this many corners get a pitched roof, over
/// each of their wings.
const HOUSE_MAX_CORNERS: usize = 64;
/// Houses up to this area, in square metres, get a pitched roof.
const HOUSE_MAX_AREA_M2: f64 = 450.0;
/// What the source says is a house is one up to this height and area, in metres and square
/// metres. Such a large one has a roof that rises up to this much, in metres, but for this share
/// of them, which are new and flat.
const KNOWN_HOUSE_M: f32 = 16.0;
const KNOWN_HOUSE_M2: f64 = 2_400.0;
const VILLA_ROOF_RISE_M: f32 = 3.4;
const FLAT_VILLAS: f64 = 0.2;
/// The lowest the walls of a house in a style are under its roof, in metres.
const LOWEST_WALL_M: f32 = 2.7;

/// Road points are no further apart than this, in metres, so that a road
/// follows the ground.
const ROAD_STEP_M: f64 = 12.0;
/// Where the ground under a road is looked at besides its middle, as shares
/// of half its width.
const ROAD_LOOKS: [f64; 4] = [-1.0, -0.5, 0.5, 1.0];
/// Where across a street that leans the ground is looked at, as shares of half its width.
const STREET_LOOKS: [f64; 7] = [-1.0, -0.66, -0.33, 0.0, 0.33, 0.66, 1.0];
/// The height of a pier's deck above the sea, in metres.
const PIER_DECK_M: f32 = 7.5;
/// How far the top of the deck's planks is below that, in metres, so that
/// roads drawn on it are not level with it.
const PIER_TOP_BELOW_M: f32 = 0.3;
/// How thick a pier's deck is with the beams under it, in metres: enough to
/// hide the foundations of what stands on it.
const PIER_THICK_M: f32 = 1.1;
/// How far a pier's piles go down from there, in metres: into the bed of the
/// sea at its far end.
const PIER_PILES_M: f32 = 15.0;
/// From how many levels up a pier's piles are too small to see.
const PILES_LOST_AFTER_LEVELS: u8 = 1;
/// How high a building is, in metres, that counts from afar as much as one of twice its ground.
const TALL_M: f32 = 12.0;
/// How many levels over the finest runways and taxiways are left out.
const STRIPS_LOST_AFTER_LEVELS: u8 = 3;

/// The spacing of places where a tree may stand, in metres.
const TREE_GRID_M: f64 = 10.0;
/// The share of suitable places that get a tree.
const TREE_SHARE: f64 = 0.4;
/// Trees are planted only on ground at least this high, in metres, which
/// keeps them off the beach and out of the sea.
const TREE_MIN_GROUND_M: f32 = 3.0;
/// The size of the cells used to tell where buildings are, in metres. Trees
/// are planted only in or next to a cell with a building.
const TOWN_CELL_M: f64 = 60.0;
/// How far the trunk of a tree goes into the ground, in metres.
const TREE_TRUNK_IN_M: f32 = 0.2;
/// How far from the edges of runways and taxiways no tree stands, in metres.
const TREELESS_M: f64 = 40.0;
/// The size of the cells used to keep trees off roofs and roads, in metres.
const KEEP_CLEAR_CELL_M: f64 = 3.0;

/// Stucco, paint and brick colours seen on walls in coastal Los Angeles.
const WALL_COLORS: [[u8; 3]; 10] = [
    [236, 230, 218],
    [226, 216, 196],
    [214, 204, 186],
    [240, 238, 232],
    [205, 196, 182],
    [222, 208, 188],
    [198, 200, 198],
    [228, 214, 200],
    [210, 190, 170],
    [186, 178, 168],
];
/// Paints seen on the boards of houses here, livelier than on large buildings.
const HOUSE_COLORS: [[u8; 3]; 12] = [
    [244, 242, 236],
    [236, 230, 218],
    [228, 214, 190],
    [176, 192, 204],
    [138, 158, 174],
    [170, 184, 160],
    [146, 152, 140],
    [214, 190, 150],
    [198, 160, 132],
    [222, 206, 130],
    [178, 172, 164],
    [120, 124, 128],
];
/// How wide the widest wing of a house is, of the side of a square as large
/// as the house.
const WING_WIDTH_SHARE: f64 = 0.7;
/// Shingle, tile and gravel colours seen on roofs.
const ROOF_COLORS: [[u8; 3]; 6] = [
    [120, 116, 112],
    [146, 100, 78],
    [98, 96, 96],
    [168, 160, 150],
    [132, 112, 98],
    [190, 186, 178],
];

/// A number between 0 and 1 that is always the same for the same input.
fn chance(seed: u64, salt: u64) -> f64 {
    let mut x = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    x = x.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    x ^= x >> 33;
    (x >> 11) as f64 / (1_u64 << 53) as f64
}

fn seed_of(position: Position) -> u64 {
    (position.0 * 1.0e7) as i64 as u64 ^ ((position.1 * 1.0e7) as i64 as u64).rotate_left(32)
}

/// Flat-ground measurements around one latitude.
#[derive(Debug, Clone, Copy)]
struct Metric {
    origin: Position,
    east_m_per_degree: f64,
}

impl Way {
    /// Whether the stretch from one point to the next is on a bridge, by
    /// the place of the first of the two.
    fn is_bridge(&self, from: usize) -> bool {
        self.bridges
            .iter()
            .any(|span| (span.first..span.last).contains(&from))
    }
}

impl Metric {
    fn at(origin: Position) -> Self {
        Self {
            origin,
            east_m_per_degree: METRES_PER_DEGREE * origin.1.to_radians().cos(),
        }
    }

    fn metres(&self, position: Position) -> (f64, f64) {
        (
            (position.0 - self.origin.0) * self.east_m_per_degree,
            (position.1 - self.origin.1) * METRES_PER_DEGREE,
        )
    }

    /// The place so many metres east and north of the origin.
    fn position(&self, metres: (f64, f64)) -> Position {
        (
            self.origin.0 + metres.0 / self.east_m_per_degree,
            self.origin.1 + metres.1 / METRES_PER_DEGREE,
        )
    }

    fn distance_m(&self, a: Position, b: Position) -> f64 {
        let (a, b) = (self.metres(a), self.metres(b));
        (a.0 - b.0).hypot(a.1 - b.1)
    }

    /// How far along a line a place on it is, in metres. `None` for a place
    /// that is further than [`ON_TRACK_M`] from it.
    fn along_m(&self, line: &[Position], place: Position) -> Option<f64> {
        let at = self.metres(place);
        let mut gone_m = 0.0;
        let mut nearest: Option<(f64, f64)> = None;
        for pair in line.windows(2) {
            let &[a, b] = pair else {
                continue;
            };
            let (a, b) = (self.metres(a), self.metres(b));
            let (east, north) = (b.0 - a.0, b.1 - a.1);
            let long_m = east.hypot(north);
            let on = ((at.0 - a.0) * east + (at.1 - a.1) * north) / long_m.max(1e-9);
            let on = on.clamp(0.0, long_m);
            let share = on / long_m.max(1e-9);
            let off_m = (a.0 + east * share - at.0).hypot(a.1 + north * share - at.1);
            if off_m < nearest.map_or(ON_TRACK_M, |(known, _)| known) {
                nearest = Some((off_m, gone_m + on));
            }
            gone_m += long_m;
        }
        nearest.map(|(_, along_m)| along_m)
    }
}

/// Drops the points of a line that lie within `tolerance_m` of the line
/// through their neighbours (Douglas and Peucker's method).
fn simplify(metric: &Metric, points: &[Position], tolerance_m: f64) -> Vec<Position> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let flat: Vec<(f64, f64)> = points.iter().map(|point| metric.metres(*point)).collect();
    let mut keep = vec![false; points.len()];
    if let Some(first) = keep.first_mut() {
        *first = true;
    }
    if let Some(last) = keep.last_mut() {
        *last = true;
    }
    let mut spans = vec![(0, points.len() - 1)];
    while let Some((from, to)) = spans.pop() {
        let (Some(a), Some(b)) = (flat.get(from), flat.get(to)) else {
            continue;
        };
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        let mut furthest = (0.0, from);
        for index in from + 1..to {
            let Some(p) = flat.get(index) else { continue };
            let distance = if length > 0.0 {
                ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / length
            } else {
                (p.0 - a.0).hypot(p.1 - a.1)
            };
            if distance > furthest.0 {
                furthest = (distance, index);
            }
        }
        if furthest.0 > tolerance_m {
            if let Some(flag) = keep.get_mut(furthest.1) {
                *flag = true;
            }
            spans.push((from, furthest.1));
            spans.push((furthest.1, to));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(point, keep)| keep.then_some(*point))
        .collect()
}

/// The area of an outline in square metres, without sign.
fn area_m2(metric: &Metric, ring: &[Position]) -> f64 {
    let flat: Vec<(f64, f64)> = ring.iter().map(|point| metric.metres(*point)).collect();
    let mut twice = 0.0;
    for (index, a) in flat.iter().enumerate() {
        let b = flat.get((index + 1) % flat.len()).unwrap_or(a);
        twice += a.0 * b.1 - b.0 * a.1;
    }
    (twice / 2.0).abs()
}

fn centre(ring: &[Position]) -> Position {
    let count = ring.len().max(1) as f64;
    let sum = ring
        .iter()
        .fold((0.0, 0.0), |sum, point| (sum.0 + point.0, sum.1 + point.1));
    (sum.0 / count, sum.1 / count)
}

/// The middle of an outline's corners, in degrees.
pub fn middle_of(ring: &[Position]) -> Position {
    centre(ring)
}

/// The least longitude and latitude of an outline, and its greatest.
fn box_around(ring: &[Position]) -> Option<[f64; 4]> {
    ring.iter().fold(None, |around: Option<[f64; 4]>, at| {
        let [west, south, east, north] = around.unwrap_or([at.0, at.1, at.0, at.1]);
        Some([
            west.min(at.0),
            south.min(at.1),
            east.max(at.0),
            north.max(at.1),
        ])
    })
}

/// Whether a position is inside an outline.
fn inside(ring: &[Position], position: Position) -> bool {
    let mut inside = false;
    for (index, a) in ring.iter().enumerate() {
        let b = ring.get((index + 1) % ring.len()).unwrap_or(a);
        if (a.1 > position.1) != (b.1 > position.1)
            && position.0 < (b.0 - a.0) * (position.1 - a.1) / (b.1 - a.1) + a.0
        {
            inside = !inside;
        }
    }
    inside
}

/// How many places across and along an outline are looked at to see how much of it
/// lies in another, and how much of it has to.
const LOOKED_AT: u32 = 60;
const LIES_IN_SHARE: f64 = 0.98;

/// Whether all of an outline but a sliver lies in another.
fn lies_in(ring: &[Position], other: &[Position]) -> bool {
    let reach = |of: fn(&Position) -> f64| {
        let low = ring.iter().map(of).fold(f64::INFINITY, f64::min);
        let high = ring.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
        (low, (high - low) / f64::from(LOOKED_AT))
    };
    let ((west, wide), (south, high)) = (reach(|at| at.0), reach(|at| at.1));
    let (mut in_ring, mut in_both) = (0_u32, 0_u32);
    for row in 0..LOOKED_AT {
        for column in 0..LOOKED_AT {
            let at = (
                west + (f64::from(column) + 0.5) * wide,
                south + (f64::from(row) + 0.5) * high,
            );
            if inside(ring, at) {
                in_ring += 1;
                in_both += u32::from(inside(other, at));
            }
        }
    }
    in_ring > 0 && f64::from(in_both) >= f64::from(in_ring) * LIES_IN_SHARE
}

/// What an infrastructure row is of, if it is a small thing that stands
/// along a street.
fn standing_kind(row: &Row) -> Option<FittingKind> {
    Some(match text(row, "class")? {
        "bench" => FittingKind::Bench,
        "waste_basket" => FittingKind::Bin,
        "post_box" => FittingKind::LetterBox,
        "drinking_water" => FittingKind::Fountain,
        "bicycle_parking" => FittingKind::BicycleStand,
        "bollard" => FittingKind::Bollard,
        // Those that sell tickets and the like are something else.
        "vending_machine"
            if tag(row, "vending")
                .is_none_or(|sold| ["drink", "water", "food"].iter().any(|w| sold.contains(w))) =>
        {
            FittingKind::VendingMachine
        }
        // A sign that points the way is no board.
        "information" if tag(row, "information") != Some("guidepost") => {
            FittingKind::InformationBoard
        }
        "bus_stop" if tag(row, "shelter") == Some("yes") => FittingKind::BusShelter,
        "bus_stop" => FittingKind::BusStop,
        _ => return None,
    })
}

/// What the source's own notes on a row say of one thing.
fn tag<'a>(row: &'a Row, name: &str) -> Option<&'a str> {
    let Some(Value::Map(notes)) = column(row, "source_tags") else {
        return None;
    };
    notes.iter().find_map(|(key, value)| match (key, value) {
        (Value::Text(key), Value::Text(value)) if key == name => Some(value.as_str()),
        _ => None,
    })
}

fn text<'a>(row: &'a Row, name: &str) -> Option<&'a str> {
    column(row, name).and_then(Value::as_str)
}

fn number(row: &Row, name: &str) -> Option<f64> {
    column(row, name).and_then(Value::as_f64)
}

fn primary_name(row: &Row) -> Option<String> {
    column(row, "names")?
        .get("primary")?
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

fn shape(row: &Row) -> Option<Shape> {
    wkb::read(column(row, "geometry")?.as_bytes()?)
}

/// Whether any text anywhere inside a value equals `wanted`.
fn mentions(value: &Value, wanted: &str) -> bool {
    match value {
        Value::Text(text) => text == wanted,
        Value::List(items) => items.iter().any(|item| mentions(item, wanted)),
        Value::Record(fields) => fields.iter().any(|(_, value)| mentions(value, wanted)),
        Value::Map(pairs) => pairs.iter().any(|(_, value)| mentions(value, wanted)),
        _ => false,
    }
}

/// How wide the road of a ramp from one road to another is, in metres.
const LINK_WIDTH_M: f32 = 5.0;
/// How wide one side of a divided main road, or a one-way main road, is, in
/// metres: three lanes.
const ONE_WAY_MAJOR_WIDTH_M: f32 = 9.9;
/// How wide a one-way through street is, in metres: two lanes.
const ONE_WAY_MINOR_WIDTH_M: f32 = 7.0;
/// How wide a path is that bicycles have to themselves, in metres: 14 feet, as
/// the one along the beach.
const CYCLEWAY_WIDTH_M: f32 = 4.3;
/// How far above the ground a deck may be all along and still be a boardwalk
/// that lies on it, in metres, and how long it is at the least: a shorter one
/// may cross a ditch that the ground does not show. Sand is uneven by half a metre.
const BOARDWALK_LOW_M: f32 = 0.6;
const BOARDWALK_LONG_M: f64 = 40.0;
/// How far apart a deck is measured against the ground, in metres.
const BOARDWALK_STEP_M: f64 = 4.0;
/// How steeply the ground rises beside a bridge when the bridge ought to
/// have begun further out, as a share.
const CUT_SLOPE: f64 = 0.08;
/// How far at a time a bridge is made longer, in metres.
const CUT_STEP_M: f64 = 2.0;
/// How much longer a bridge is made at each end at most, in metres.
const CUT_MOST_M: f64 = 20.0;
/// How near a railway's line the end of a bridge must be to be on it, in
/// metres: less than half way to the track beside it.
const ON_TRACK_M: f64 = 1.0;
/// How high the rails of a bridge are over a road they cross, at least, in
/// metres: room for a lorry, and the deck.
const RAIL_OVER_ROAD_M: f64 = 5.8;
/// How steep the ramp up to a railway bridge is, as the share of its length
/// that it climbs. Trams take twice as much.
const RAIL_RAMP_SLOPE: f64 = 0.05;
/// How near a track runs to another that is on the same structure, in metres, and how
/// nearly the same way, as a cosine.
const RAIL_BESIDE_M: f64 = 14.0;
const RAIL_BESIDE_COS: f64 = 0.97;
/// How far apart the places are at which a track is made as high as the one beside it, and
/// how far from the foot of its ramp it is so in full, in metres.
const RAIL_LEVEL_EVERY_M: f64 = 10.0;
const RAIL_LEVEL_WITHIN_M: f64 = 45.0;
/// How steep a ramp may be where a road leaves it too little room.
const RAIL_STEEPEST: f64 = 0.1;
/// How many more roads a railway bridge is taken over, at most, because they
/// are too near its ends.
const ROADS_MOST: usize = 12;
/// Two points of a road closer than this are one, in metres.
const SAME_POINT_M: f64 = 0.05;

/// The parts of a segment that are on bridges, as fractions of its length,
/// in order and apart.
fn bridge_shares(row: &Row) -> Vec<(f64, f64)> {
    flagged_shares(row, "is_bridge")
}

/// The parts of a segment that a flag of the source is on, as fractions of its length, in
/// order and apart.
fn flagged_shares(row: &Row, flag: &str) -> Vec<(f64, f64)> {
    let Some(Value::List(rules)) = column(row, "road_flags") else {
        return Vec::new();
    };
    let shares: Vec<(f64, f64)> = rules
        .iter()
        .filter(|rule| {
            rule.get("values")
                .is_some_and(|values| mentions(values, flag))
        })
        .map(|rule| match rule.get("between") {
            Some(Value::List(ends)) => match ends.as_slice() {
                [from, to] => (from.as_f64().unwrap_or(0.0), to.as_f64().unwrap_or(1.0)),
                _ => (0.0, 1.0),
            },
            _ => (0.0, 1.0),
        })
        .collect();
    apart(shares)
}

/// How many bridges up the parts of a segment are, as the source says, each as fractions of
/// its length. What it says nothing of is on the ground, or is the first bridge over it.
fn level_shares(row: &Row) -> Vec<(f64, f64, i8)> {
    let Some(Value::List(rules)) = column(row, "level_rules") else {
        return Vec::new();
    };
    rules
        .iter()
        .filter_map(|rule| {
            let level = rule.get("value")?.as_f64()?.clamp(-9.0, 9.0) as i8;
            let (from, to) = match rule.get("between") {
                Some(Value::List(ends)) => match ends.as_slice() {
                    [from, to] => (from.as_f64().unwrap_or(0.0), to.as_f64().unwrap_or(1.0)),
                    _ => (0.0, 1.0),
                },
                _ => (0.0, 1.0),
            };
            Some((from, to, level))
        })
        .collect()
}

/// A bridge cut where the map has it go from one level to another: from where to where in
/// metres along a segment of a length, and how many bridges up.
fn levelled(
    (from_m, to_m): (f64, f64),
    levels: &[(f64, f64, i8)],
    long_m: f64,
) -> Vec<(f64, f64, i8)> {
    let mut cuts: Vec<f64> = levels
        .iter()
        .flat_map(|(from, to, _)| [from * long_m, to * long_m])
        .filter(|cut_m| (from_m + SAME_POINT_M..to_m - SAME_POINT_M).contains(cut_m))
        .chain([from_m, to_m])
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.windows(2)
        .filter_map(|pair| {
            let &[a, b] = pair else { return None };
            let middle = (a + b) / 2.0 / long_m.max(SAME_POINT_M);
            let level = levels
                .iter()
                .find(|(from, to, _)| (*from..=*to).contains(&middle))
                .map_or(1, |(_, _, level)| (*level).max(1));
            Some((a, b, level))
        })
        .collect()
}

/// Stretches in their order, with those that touch or overlap made one.
fn apart(mut shares: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    shares.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut apart: Vec<(f64, f64)> = Vec::new();
    for (from, to) in shares {
        match apart.last_mut() {
            Some(last) if from <= last.1 => last.1 = last.1.max(to),
            _ => apart.push((from, to)),
        }
    }
    apart
}

/// Whether everything on wheels is kept from going one way along a
/// segment, whoever it is: `heading` is `forward` or `backward`.
fn is_closed_to(row: &Row, heading: &str) -> bool {
    let Some(Value::List(rules)) = column(row, "access_restrictions") else {
        return false;
    };
    rules.iter().any(|rule| {
        let Some(Value::Record(when)) = rule.get("when") else {
            return false;
        };
        rule.get("access_type").and_then(Value::as_str) == Some("denied")
            && !matches!(rule.get("between"), Some(Value::List(_)))
            && when.iter().all(|(name, value)| match name.as_ref() {
                "heading" => value.as_str() == Some(heading),
                _ => matches!(value, Value::Null),
            })
    })
}

/// The most a wall's colour stands out from grey: the share of its strongest part that its
/// weakest lacks.
const PAINT_VIVID_MOST: f64 = 0.55;

/// The colour of a wall as paint in the sun has it. Mappers write the name of a colour,
/// and a green house is not the green of a lamp.
fn as_painted(color: [u8; 3]) -> [u8; 3] {
    let strongest = f64::from(color.into_iter().max().unwrap_or(0));
    let weakest = f64::from(color.into_iter().min().unwrap_or(0));
    let vivid = (strongest - weakest) / strongest.max(1.0);
    if vivid <= PAINT_VIVID_MOST {
        return color;
    }
    let keeps = PAINT_VIVID_MOST / vivid;
    color.map(|part| (strongest - (strongest - f64::from(part)) * keeps).round() as u8)
}

/// A colour written as `#rrggbb`.
fn hex_color(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

fn point(position: Position) -> GeoPoint {
    GeoPoint::new(position.0, position.1)
}

/// How far from a place a building is looked for, when the place is not
/// inside one, in metres.
const PLACE_REACH_M: f64 = 12.0;
/// The size of the squares buildings and roads are sorted into to find
/// the ones near a place, in metres.
const NEAR_CELL_M: f64 = 80.0;
/// A point on a street in metres east and north, and how much farther
/// off it counts as being than it is, in metres.
type StreetPoint = (f64, f64, f64);
/// How much farther off a service road counts as being than a street when
/// a door's wall is chosen, in metres: a shop opens on its street unless
/// the only way to it is a lane.
const BACK_LANE_FARTHER_M: f64 = 40.0;
/// The shortest wall a door is put in, in metres.
const SHORTEST_DOOR_WALL_M: f64 = 2.6;
/// The lowest walls a place is put behind, in metres.
const LOWEST_SHOP_WALL_M: f32 = 2.6;
/// The most the floor of a shop is over the ground at its door, in metres:
/// some six steps.
const SHOP_RISES_M: f32 = 1.05;
/// The smallest building a place is put in, in square metres.
const SMALLEST_SHOP_M2: f64 = 20.0;

/// A place people go into, in one of the city's buildings.
#[derive(Debug, Clone, Copy)]
struct Shopfront {
    /// Which of the city's buildings, by its position in the list.
    building: usize,
    /// The wall the door is in, and how far along it.
    edge: u16,
    along: f32,
    /// Its floor, which lies over the ground at the door and in the room, in
    /// metres.
    floor_m: f32,
    /// The kind of shop, as `ShopKind::index` gives it, or of hall, as `Hall::kind` does.
    kind: u8,
    seed: u32,
}

/// What a place is to be made.
#[derive(Debug, Clone, Copy)]
enum Wanted {
    Shop(ShopKind),
    /// A hall, with its building if that is known.
    Hall(Hall, Option<usize>),
    /// A fire station, in the same way, with its number.
    Fire(Option<usize>, Option<u32>),
}

/// The distance from a point to a stretch between two others, in metres,
/// and how far along the stretch the nearest point is, 0 to 1.
fn to_stretch(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length2 = dx * dx + dy * dy;
    let along = if length2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let nearest = (a.0 + dx * along, a.1 + dy * along);
    ((p.0 - nearest.0).hypot(p.1 - nearest.1), along)
}

/// A set of the cells of a grid, one bit for each.
struct CellSet {
    columns: i64,
    rows: i64,
    bits: Vec<u64>,
}

impl CellSet {
    /// An empty set over a grid of this many columns and rows.
    fn new(columns: i64, rows: i64) -> Self {
        let (columns, rows) = (columns.max(0), rows.max(0));
        Self {
            columns,
            rows,
            bits: vec![0; ((columns * rows) as usize).div_ceil(64)],
        }
    }

    fn bit(&self, x: i64, y: i64) -> Option<(usize, u64)> {
        ((0..self.columns).contains(&x) && (0..self.rows).contains(&y)).then(|| {
            let index = (y * self.columns + x) as usize;
            (index / 64, 1 << (index % 64))
        })
    }

    /// Puts a cell in the set. A cell off the grid is left out.
    fn insert(&mut self, x: i64, y: i64) {
        if let Some((word, mask)) = self.bit(x, y)
            && let Some(bits) = self.bits.get_mut(word)
        {
            *bits |= mask;
        }
    }

    /// Whether a cell is in the set. A cell off the grid never is.
    fn contains(&self, x: i64, y: i64) -> bool {
        self.bit(x, y)
            .and_then(|(word, mask)| self.bits.get(word).map(|bits| bits & mask != 0))
            .unwrap_or(false)
    }
}

/// A building with what the detail chain needs to know about it.
#[derive(Debug, Clone)]
struct Sited {
    building: Building,
    area_m2: f64,
    centre: Position,
    /// Whether its roof was measured.
    is_measured: bool,
    /// The courts that the map has in it.
    round: courts::Round,
}

/// A road with the class it came with.
#[derive(Debug, Clone)]
struct Way {
    kind: RoadKind,
    width_m: f32,
    points: Vec<Position>,
    /// What the street is called.
    name: Option<std::sync::Arc<str>>,
    on_pier: bool,
    /// Whether its traffic all goes the way the points run.
    one_way: bool,
    bridges: Vec<Span>,
    /// Which trains run along it, on a railway.
    trains: ow_built::Trains,
    /// The roundabout it is part of, if it is.
    round: Option<ow_built::Round>,
    /// Whether it goes up in steps.
    steps: bool,
}

/// A part of a way that is on a bridge.
#[derive(Debug, Clone, Copy)]
struct Span {
    /// The places of its first and last points among the way's points.
    first: usize,
    last: usize,
    /// How high the deck is at each, in metres.
    from_m: f32,
    to_m: f32,
    /// How many bridges up it is, as the map says: 1 over the ground, 2 over one of those.
    level: i8,
}

impl Way {
    /// Has the points run the other way.
    fn turn_round(&mut self) {
        let last = self.points.len().saturating_sub(1);
        self.points.reverse();
        self.bridges = self
            .bridges
            .iter()
            .rev()
            .map(|span| Span {
                first: last.saturating_sub(span.last),
                last: last.saturating_sub(span.first),
                from_m: span.to_m,
                to_m: span.from_m,
                level: span.level,
            })
            .collect();
    }
}

/// A straight stretch of deck: how far along its way each end is and how
/// high, in metres.
#[derive(Debug, Clone, Copy)]
struct Deck {
    from: (f64, f64),
    to: (f64, f64),
}

impl Deck {
    /// How high it is so far along the way, in metres.
    fn height_m(&self, at_m: f64) -> f64 {
        let long_m = (self.to.0 - self.from.0).max(1e-6);
        self.from.1 + (self.to.1 - self.from.1) * (at_m - self.from.0) / long_m
    }
}

/// A straight stretch of a railway's bridge on the plan.
#[derive(Debug, Clone, Copy)]
struct RailDeck {
    from: Plan,
    to: Plan,
    /// How high it is at both ends, in metres.
    heights_m: (f64, f64),
}

impl RailDeck {
    /// How high it is beside a place on a track that goes `toward`, one metre long, if it
    /// runs along that track and close to it.
    fn height_beside_m(&self, at: Plan, toward: Plan) -> Option<f64> {
        let along = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        let long_m = along.0.hypot(along.1).max(1e-6);
        if (along.0 * toward.0 + along.1 * toward.1).abs() < long_m * RAIL_BESIDE_COS {
            return None;
        }
        let out = (at.0 - self.from.0, at.1 - self.from.1);
        let gone_m = (out.0 * along.0 + out.1 * along.1) / long_m;
        let off_m = (out.0 * along.1 - out.1 * along.0).abs() / long_m;
        let is_beside = (-1.0..long_m + 1.0).contains(&gone_m) && off_m < RAIL_BESIDE_M;
        let share = (gone_m / long_m).clamp(0.0, 1.0);
        is_beside.then_some(self.heights_m.0 + (self.heights_m.1 - self.heights_m.0) * share)
    }
}

/// Where two stretches cross on the plan, as shares of each.
fn crossing(a: ((f64, f64), (f64, f64)), b: ((f64, f64), (f64, f64))) -> Option<(f64, f64)> {
    let along = (a.1.0 - a.0.0, a.1.1 - a.0.1);
    let other = (b.1.0 - b.0.0, b.1.1 - b.0.1);
    let turn = along.0 * other.1 - along.1 * other.0;
    if turn.abs() < 1e-9 {
        return None;
    }
    let apart = (b.0.0 - a.0.0, b.0.1 - a.0.1);
    let s = (apart.0 * other.1 - apart.1 * other.0) / turn;
    let t = (apart.0 * along.1 - apart.1 * along.0) / turn;
    ((0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t)).then_some((s, t))
}

/// A point of a road as it is laid.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LaidPoint {
    at: Position,
    height_m: f32,
    /// Whether the stretch from here to the next point is on a bridge.
    on_bridge: bool,
}

/// The least a footpath leans to be laid aslant, as metres up for each metre across.
const LEANS_FROM: f32 = 0.03;
/// How far a footpath may be off the ground between two of its points, in metres, and how near
/// together they get at most for it, in metres.
const PATH_OFF_M: f32 = 0.05;
const PATH_STEP_LEAST_M: f64 = 1.5;
/// The same for a street: the least it leans, how far the ground may be over it, how much more
/// than that between two of its points, and how near together they get. Its surface is drawn
/// 8 cm over its height, so that much is hidden.
const STREET_LEANS_FROM: f32 = 0.01;
const STREET_UNDER_M: f32 = 0.04;
const STREET_HIGHER_M: f32 = 0.02;
const STREET_STEP_LEAST_M: f64 = 2.0;
/// The most a street leans, as metres up for each metre across. The ground is graded for it and
/// steeper than a few hundredths only in tight bends, where whoever is on it stands on the
/// ground all the same and would be up to the chest in a street that did not lean with it.
const STREET_LEANS_MOST: f32 = 0.5;
/// How far from a corner a footpath begins to turn, in metres.
const PATH_ROUND_M: f64 = 4.0;
/// How much of the shorter side of a corner that is at most, and the least it is worth
/// rounding, in metres.
const PATH_ROUND_SHARE: f64 = 0.45;
const PATH_ROUND_LEAST_M: f64 = 0.4;
/// How far a footpath turns at a corner before it is rounded, and at each point of the curve
/// then, in radians.
const PATH_TURN_RAD: f64 = 0.26;

/// How a way is laid on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lays {
    /// As a footpath, as steep to a side as the ground is.
    Path,
    /// As a street, over the highest ground under it.
    Street,
}

impl Lays {
    /// How ways of a kind are laid, or `None` for those that are level from side to side.
    fn of(kind: RoadKind) -> Option<Self> {
        match kind {
            RoadKind::Path => Some(Self::Path),
            RoadKind::Motorway
            | RoadKind::Major
            | RoadKind::Minor
            | RoadKind::Residential
            | RoadKind::Service => Some(Self::Street),
            RoadKind::Rail | RoadKind::Runway => None,
        }
    }

    /// The least it leans to be laid aslant, as metres up for each metre across.
    fn leans_from(self) -> f32 {
        match self {
            Self::Path => LEANS_FROM,
            Self::Street => STREET_LEANS_FROM,
        }
    }

    /// Whether it has to have a point where it would lie so many metres higher with one.
    fn needs(self, higher_m: f32) -> bool {
        match self {
            Self::Path => higher_m.abs() > PATH_OFF_M,
            Self::Street => higher_m > STREET_HIGHER_M,
        }
    }

    /// How near together its points get at most to follow the ground, in metres.
    fn step_least_m(self) -> f64 {
        match self {
            Self::Path => PATH_STEP_LEAST_M,
            Self::Street => STREET_STEP_LEAST_M,
        }
    }
}

/// How a way lies at a place.
#[derive(Debug, Clone, Copy)]
struct Lies {
    at: Position,
    /// The height of its middle, in metres.
    height_m: f32,
    /// How much it rises to its left, as metres up for each metre across.
    lean: f32,
}

/// A place to the nearest centimetre or so, to tell where ways meet.
type Meeting = (i64, i64);

fn meeting(at: Position) -> Meeting {
    ((at.0 * 1e7).round() as i64, (at.1 * 1e7).round() as i64)
}

/// A place on the plan, in metres east and north of an origin.
type Plan = (f64, f64);

/// A square of the map, for finding what is near.
type Cell = (i64, i64);

/// How many cells there are to a degree: each is about 30 metres across.
const CELLS_PER_DEGREE: f64 = 4000.0;

/// The cells a stretch of line may go through.
fn cells(pair: &[Position]) -> impl Iterator<Item = Cell> + use<> {
    let cell = |degrees: f64| (degrees * CELLS_PER_DEGREE).floor() as i64;
    let (a, b) = match pair {
        [a, b] => (*a, *b),
        _ => ((0.0, 0.0), (0.0, 0.0)),
    };
    let (west, east) = (cell(a.0.min(b.0)), cell(a.0.max(b.0)));
    let (south, north) = (cell(a.1.min(b.1)), cell(a.1.max(b.1)));
    (west..=east).flat_map(move |x| (south..=north).map(move |y| (x, y)))
}

/// How many times over the heights where bridges meet are evened out. A
/// viaduct is seldom more than a few dozen pieces long.
const DECK_ROUNDS: usize = 400;

/// What a build of the built layer holds, for the manifest and the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    /// Building outlines read from the source inside the region.
    pub buildings_in_source: usize,
    /// Buildings in the finest level.
    pub buildings: usize,
    /// Buildings whose height came from the source and was not estimated.
    pub buildings_with_height: usize,
    /// Buildings whose height and roof were measured.
    pub buildings_measured: usize,
    /// Buildings whose height is a guess.
    pub heights_guessed: usize,
    /// Buildings whose roof is a guess.
    pub roofs_guessed: usize,
    /// Outlines left out because nothing stood there when it was measured.
    pub buildings_absent: usize,
    /// Buildings the source does not have, added because their roofs were measured.
    pub buildings_added: usize,
    /// Road, rail and path lines read from the source inside the region.
    pub roads_in_source: usize,
    /// Lines left out because they are ferries, or tunnels under too little ground.
    pub roads_left_out: usize,
    /// Lines in the finest level, before cutting at tile edges.
    pub roads: usize,
    /// Stretches of streets for people on foot laid from wall to wall.
    pub malls: usize,
    /// Pieces of grass in the middle of wide streets.
    pub medians: usize,
    /// Roundabouts found.
    pub roundabouts: usize,
    /// Trees planted.
    pub trees: usize,
    /// Trees that stand where one was measured.
    pub trees_measured: usize,
    /// Names placed.
    pub labels: usize,
    /// Places in the source inside the region that sell something.
    pub places_in_source: usize,
    /// How many buildings people walk into that are no shops.
    pub halls: usize,
    /// Courtyards that buildings stand round.
    pub courts: usize,
    /// Those of the map that do not fit their building.
    pub courts_left_out: usize,
    /// The ways into courtyards under the buildings.
    pub ways_into_courts: usize,
    /// Those of these ways that the map does not have.
    pub passages_guessed: usize,
    /// Places given a door in a building.
    pub places: usize,
    /// Piers given a deck.
    pub piers: usize,
    /// Pieces of wall, fence and hedge, before cutting at tile edges.
    pub barriers: usize,
    /// Pieces of them between the gardens of houses, which the source does not have.
    pub garden_fences: usize,
    /// Poles and towers that carry wires.
    pub poles: usize,
    /// Wires, each from pole to pole.
    pub wires: usize,
    /// Places where trams stop.
    pub tram_stops: usize,
    /// Platforms beside their tracks.
    pub platforms: usize,
    /// Places where trains with people stop.
    pub train_stops: usize,
    /// Gates of level crossings.
    pub crossing_gates: usize,
    /// Small things the source knows to stand along the streets.
    pub standing: usize,
    /// How many flagpoles were put up.
    pub flagpoles: usize,
    /// How many picnic tables were put in the parks.
    pub picnic_tables: usize,
    /// How many things were put on beaches and quays, by sports grounds and where trails begin.
    pub set_out: usize,
    /// How many signs were put beside the roads.
    pub road_signs: usize,
    /// Car parks and aprons.
    pub car_parks: usize,
    /// How many sports grounds, playgrounds and parts of golf courses there are.
    pub grounds: usize,
    /// Floating docks of harbours.
    pub docks: usize,
    /// Boats moored at them.
    pub boats: usize,
    /// Pumps of gas stations.
    pub pumps: usize,
    /// Tiles written.
    pub tiles: usize,
    /// Bytes written.
    pub bytes: u64,
}

/// How far from the middle of a road no building is added, in metres.
const ROAD_HALF_M: f64 = 5.0;

/// Everything the built layer of a region is made from.
pub struct City<'a> {
    bounds: GeoRect,
    metric: Metric,
    elevation: &'a (dyn Heights + Sync),
    scene: &'a Mosaic,
    /// What was measured of the region, the trees in it that no street has yet, and how many of
    /// those there are at most on a hectare.
    survey: Option<&'a Survey>,
    /// The day it was measured, as YYYY-MM-DD.
    survey_date: String,
    measured_trees: Option<measured::Standing>,
    /// How high and wide the trees measured along each street are, by the street's number.
    street_sizes: HashMap<u64, (f64, f64)>,
    most_trees: usize,
    /// What a tree far higher than it is wide is, if the region says so.
    slender_trees: Option<ow_built::TreeSpecies>,
    buildings: Vec<Sited>,
    /// The roads and the buildings by where they are.
    last_near: barriers::LastNear,
    whereabouts: places::Whereabouts,
    ways: Vec<Way>,
    piers: Vec<Vec<Position>>,
    /// Where each stretch of railway that is on a bridge begins and ends.
    rail_bridges: Vec<(Position, Position)>,
    /// Roads with tunnels on them that are not dug yet.
    bored: Vec<tunnels::Bored>,
    /// The stretches of road in tunnels.
    under: Vec<tunnels::Under>,
    tunnels: Vec<tunnels::Tunnel>,
    /// Whether the ground was graded for the roads already.
    is_graded: bool,
    /// Where trams stop, and beside what.
    trams: trams::Trams,
    /// Where trains stop, and beside what.
    trains: trams::Trams,
    /// What the region says of its railways.
    rails: Vec<crate::region::RailRule>,
    fire_stations: Vec<crate::region::FireStation>,
    public_names: Vec<String>,
    /// Where the region says that steps go down from piers.
    pier_steps: Vec<crate::region::PierSteps>,
    trees: Vec<Tree>,
    /// Those along the streets.
    street_trees: Vec<Tree>,
    /// The grass in the middle of wide streets, by the four corners of each piece in metres,
    /// going round to the left, and the trees that stand on it.
    medians: Vec<[(f64, f64); 4]>,
    /// The islands in the middles of the roundabouts.
    islands: Vec<roundabouts::Island>,
    /// Where roads are level from side to side for others that meet them.
    meetings: camber::Meetings,
    median_trees: Vec<Tree>,
    /// The lines of streets for people on foot, until they are laid from wall to wall.
    malls: Vec<Vec<Position>>,
    /// The ways for people and the drives that the map has in tunnels, until the courts are
    /// open, and which of the ways those are that led into one.
    passages: Vec<Way>,
    led_under: BTreeMap<usize, usize>,
    /// The outlines of the courts that buildings stand round.
    open_to_the_sky: Vec<Vec<Position>>,
    /// The trees in the streets that only people on foot use.
    mall_trees: Vec<Tree>,
    standing: Vec<Standing>,
    /// The middles of the helipads, until the buildings are in.
    helipads: Vec<Position>,
    /// Car parks and aprons.
    car_parks: Vec<car_parks::Lot>,
    /// Docks and berths.
    afloat: Vec<harbours::Afloat>,
    /// The outlines of land that is mown, and what it is.
    mown: Vec<(ow_built::PavedKind, Vec<Position>)>,
    /// The points of named streets, and where two of them cross.
    corners: crossroads::Corners,
    crossroads: Vec<Crossroads>,
    /// The outlines of pools and ponds, where no tree stands.
    waters: Vec<Vec<Position>>,
    /// Barriers, poles and wires.
    lines: barriers::Barriers,
    labels: Vec<Label>,
    shopfronts: Vec<Shopfront>,
    /// The buildings people live in, and those that are halls by themselves.
    homes: HashSet<usize>,
    halls: BTreeMap<usize, Hall>,
    /// How often buildings are in each style, and where.
    styles: Vec<crate::region::StyleMix>,
    /// Which trees are planted where.
    tree_mixes: Vec<crate::region::TreeMix>,
    summary: Summary,
}

impl<'a> City<'a> {
    /// An empty city for a region.
    pub fn new(bounds: GeoRect, elevation: &'a (dyn Heights + Sync), scene: &'a Mosaic) -> Self {
        let middle = (
            ((bounds.west_rad + bounds.east_rad) / 2.0).to_degrees(),
            ((bounds.south_rad + bounds.north_rad) / 2.0).to_degrees(),
        );
        Self {
            bounds,
            metric: Metric::at(middle),
            elevation,
            scene,
            survey: None,
            slender_trees: None,
            survey_date: String::new(),
            measured_trees: None,
            street_sizes: HashMap::new(),
            most_trees: 0,
            buildings: Vec::new(),
            last_near: barriers::LastNear::default(),
            whereabouts: places::Whereabouts::default(),
            ways: Vec::new(),
            piers: Vec::new(),
            rail_bridges: Vec::new(),
            bored: Vec::new(),
            under: Vec::new(),
            tunnels: Vec::new(),
            is_graded: false,
            trams: trams::Trams::default(),
            trains: trams::Trams::default(),
            rails: Vec::new(),
            fire_stations: Vec::new(),
            public_names: Vec::new(),
            pier_steps: Vec::new(),
            trees: Vec::new(),
            street_trees: Vec::new(),
            medians: Vec::new(),
            islands: Vec::new(),
            meetings: camber::Meetings::default(),
            median_trees: Vec::new(),
            malls: Vec::new(),
            passages: Vec::new(),
            led_under: BTreeMap::new(),
            open_to_the_sky: Vec::new(),
            mall_trees: Vec::new(),
            standing: Vec::new(),
            helipads: Vec::new(),
            car_parks: Vec::new(),
            afloat: Vec::new(),
            mown: Vec::new(),
            corners: crossroads::Corners::default(),
            crossroads: Vec::new(),
            waters: Vec::new(),
            lines: barriers::Barriers::default(),
            labels: Vec::new(),
            shopfronts: Vec::new(),
            homes: HashSet::new(),
            halls: BTreeMap::new(),
            styles: Vec::new(),
            tree_mixes: Vec::new(),
            summary: Summary::default(),
        }
    }

    /// Keeps these pools and ponds clear of trees.
    pub fn keep_clear_of(&mut self, waters: &[waters::Water]) {
        let rings = waters.iter().map(|water| water.ring().to_vec());
        self.waters.extend(rings);
    }

    /// Says that the ground given is graded for the roads that are to come.
    pub fn lies_on_graded_ground(&mut self) {
        self.is_graded = true;
    }

    /// What has been gathered so far.
    pub fn summary(&self) -> Summary {
        self.summary
    }

    fn within(&self, position: Position) -> bool {
        self.bounds
            .contains(position.1.to_radians(), position.0.to_radians())
    }

    /// The height of the ground at a position, in metres. Ground below sea
    /// level counts as the sea surface, as it does in the terrain.
    fn ground_m(&self, position: Position) -> f32 {
        self.elevation
            .sample(position.1, position.0)
            .unwrap_or(0.0)
            .max(0.0)
    }

    fn on_pier(&self, position: Position) -> bool {
        self.piers.iter().any(|pier| inside(pier, position))
    }

    /// The height things stand on at a position: the ground, or a pier's
    /// deck.
    fn standing_m(&self, position: Position) -> f32 {
        let ground = self.ground_m(position);
        if self.on_pier(position) {
            ground.max(PIER_DECK_M)
        } else {
            ground
        }
    }

    /// Adds the small things along the streets that the source knows of from
    /// infrastructure rows. Call after the piers are in, which some stand on.
    pub fn add_standing(&mut self, rows: &[Row]) {
        for row in rows {
            let (Some(kind), Some(Shape::Point(position))) = (standing_kind(row), shape(row))
            else {
                continue;
            };
            if self.within(position) {
                self.standing.push(Standing {
                    kind,
                    point: point(position),
                    base_m: self.standing_m(position),
                    heading_rad: None,
                });
                self.summary.standing += 1;
            }
        }
    }

    /// Adds piers from infrastructure rows. Call before the buildings and
    /// roads, which stand on the decks. A pier becomes a deck on piles.
    pub fn add_infrastructure(&mut self, rows: &[Row]) {
        self.trams.add(rows, false);
        self.trains.add(rows, true);
        let mut piers: Vec<Vec<Position>> = Vec::new();
        for row in rows {
            let of_a_railway =
                text(row, "class") == Some("bridge") && tag(row, "railway").is_some();
            if of_a_railway && let Some(Shape::Lines(lines)) = shape(row) {
                let ends = |line: &Vec<Position>| Some((*line.first()?, *line.last()?));
                self.rail_bridges.extend(lines.iter().filter_map(ends));
            }
            if text(row, "class") != Some("pier") {
                continue;
            }
            let Some(Shape::Areas(areas)) = shape(row) else {
                continue;
            };
            for rings in areas {
                let Some(outline) = rings.first() else {
                    continue;
                };
                let mut ring = outline.clone();
                if ring.first() == ring.last() {
                    ring.pop();
                }
                let ring = simplify(&self.metric, &ring, OUTLINE_TOLERANCE_M);
                if ring.len() < 3 || !self.within(centre(&ring)) {
                    continue;
                }
                if let Some(name) = primary_name(row) {
                    self.labels.push(Label {
                        point: point(centre(&ring)),
                        height_m: PIER_DECK_M,
                        text: name,
                        kind: LabelKind::Landmark,
                        rank: 2,
                    });
                }
                piers.push(ring);
            }
        }
        // The map can have one pier twice, as what it is and as the part of it
        // people walk on. The larger is the pier.
        piers.sort_by(|a, b| area_m2(&self.metric, b).total_cmp(&area_m2(&self.metric, a)));
        for ring in piers {
            if self.piers.iter().any(|pier| lies_in(&ring, pier)) {
                continue;
            }
            self.buildings.push(Sited {
                area_m2: area_m2(&self.metric, &ring),
                centre: centre(&ring),
                is_measured: false,
                building: Building {
                    footprint: ring.iter().map(|p| point(*p)).collect(),
                    base_m: PIER_DECK_M - PIER_TOP_BELOW_M - PIER_THICK_M,
                    height_m: PIER_THICK_M,
                    roof: Roof::Deck,
                    roof_height_m: PIER_PILES_M,
                    wall_color: [112, 96, 80],
                    roof_color: [150, 132, 110],
                    purpose: ow_built::Purpose::Other,
                    style: ow_built::Style::Plain,
                    ground_m: Vec::new(),
                    courts: Vec::new(),
                    stilts: None,
                },
                round: courts::Round::default(),
            });
            self.piers.push(ring);
            self.summary.piers += 1;
        }
    }

    /// Adds buildings from building rows.
    pub fn add_buildings(&mut self, rows: &[Row]) {
        for row in rows {
            if column(row, "is_underground").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let Some(Shape::Areas(areas)) = shape(row) else {
                continue;
            };
            for rings in areas {
                let Some(outline) = rings.first() else {
                    continue;
                };
                let mut ring = outline.clone();
                if ring.first() == ring.last() {
                    ring.pop();
                }
                if ring.len() < 3 || !self.within(centre(&ring)) {
                    continue;
                }
                self.summary.buildings_in_source += 1;
                let ring = simplify(&self.metric, &ring, OUTLINE_TOLERANCE_M);
                let (round, courts_m2) = self.courts_in(rings.get(1..).unwrap_or_default());
                let area = area_m2(&self.metric, &ring) - courts_m2;
                if ring.len() < 3 || area < SMALLEST_BUILDING_M2 {
                    continue;
                }
                self.put_building(row, (ring, round), area);
            }
        }
        self.summary.buildings = self.buildings.len() - self.summary.piers;
    }

    /// Puts up what a row tells of, over an outline of so many square metres.
    fn put_building(
        &mut self,
        row: &Row,
        (ring, round): (Vec<Position>, courts::Round),
        area: f64,
    ) {
        let Some(mut sited) = self.building(row, ring, &round, area) else {
            self.summary.buildings_absent += 1;
            return;
        };
        sited.round = round;
        let roof_m = match sited.building.roof {
            Roof::Flat => 0.0,
            _ => sited.building.roof_height_m,
        };
        let high_m = sited.building.height_m - FOUNDATION_M + roof_m;
        let tower = self.made_for(row, &mut sited, high_m);
        let parts = self.opened(row, sited, high_m);
        let first = self.buildings.len();
        self.buildings.extend(parts);
        if halls::is_home(row) {
            self.homes.extend(first..self.buildings.len());
        }
        if let Some(hall) = halls::of_building(row) {
            self.halls.insert(first, hall);
        }
        self.buildings.extend(tower);
    }

    /// Puts up the plain buildings that were measured where the map has none, clear of the
    /// roads in the rows of the segments.
    pub fn add_forgotten(&mut self, segments: &[Row]) -> Result<(), String> {
        let Some(survey) = self.survey else {
            return Ok(());
        };
        let is_wide = |row: &&Row| {
            let class = text(row, "class").unwrap_or("");
            !matches!(class, "footway" | "path" | "steps" | "pedestrian")
        };
        let shapes = segments.iter().filter(is_wide).filter_map(shape);
        let roads: Vec<Vec<Position>> = shapes
            .filter_map(|shape| match shape {
                Shape::Lines(lines) => Some(lines),
                _ => None,
            })
            .flatten()
            .collect();
        let mut found: Vec<Vec<Position>> = Vec::new();
        survey.each_part(&mut |part, own| self.find_forgotten(part, own, &roads, &mut found))?;
        // In the same order however the survey is cut into parts.
        found.sort_by(|a, b| {
            let (a, b) = (centre(a), centre(b));
            a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0))
        });
        for ring in found {
            let area = area_m2(&self.metric, &ring);
            if self.within(centre(&ring)) {
                self.summary.buildings_added += 1;
                self.put_building(&Row::new(), (ring, courts::Round::default()), area);
            }
        }
        self.summary.buildings = self.buildings.len() - self.summary.piers;
        Ok(())
    }

    /// Finds them in the part of the survey that is in memory, on its `own` squares.
    fn find_forgotten(
        &self,
        survey: &Survey,
        own: &Window,
        roads: &[Vec<Position>],
        found: &mut Vec<Vec<Position>>,
    ) {
        let mut cover = Cover::new(survey);
        for sited in &self.buildings {
            let corners = sited.building.footprint.iter();
            let ring: Vec<Position> = corners
                .map(|at| (at.longitude_deg, at.latitude_deg))
                .collect();
            if cover.reaches(survey, &ring) {
                cover.add_roof(survey, &ring);
            }
        }
        for ring in found.iter() {
            if cover.reaches(survey, ring) {
                cover.add_roof(survey, ring);
            }
        }
        for line in roads {
            if cover.reaches(survey, line) {
                cover.add_road(survey, line, ROAD_HALF_M);
            }
        }
        let patches = forgotten(survey, &cover, self.elevation, self.scene);
        let is_own = |patch: &&Vec<(i64, i64)>| patch.first().is_some_and(|it| own.contains(*it));
        for patch in patches.iter().filter(is_own) {
            let Some(ring) = outline(survey, &cover, self.elevation, patch) else {
                continue;
            };
            // Several smooth parts may be of one roof.
            cover.add_roof(survey, &ring);
            found.push(ring);
        }
    }

    /// The building with an outline. `None` if the survey shows that nothing stands there.
    fn building(
        &mut self,
        row: &Row,
        ring: Vec<Position>,
        round: &courts::Round,
        area: f64,
    ) -> Option<Sited> {
        let middle = centre(&ring);
        let seed = seed_of(middle);
        let stands: Vec<f32> = ring.iter().map(|p| self.standing_m(*p)).collect();
        let lowest = stands.iter().copied().fold(f32::INFINITY, f32::min);
        let highest = stands.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let given = number(row, "height").filter(|height| *height > 1.0);
        let measured = match self.measured((&ring, round), area, highest, given) {
            Found::Nothing if !self.is_newer_than_survey(row) => return None,
            Found::Nothing | Found::Unknown => None,
            Found::Roof(measured) => Some(measured),
        };
        self.summary.buildings_measured += usize::from(measured.is_some());
        if given.is_some() {
            self.summary.buildings_with_height += 1;
        }
        let floors = number(row, "num_floors").filter(|floors| *floors >= 1.0);
        let is_told = measured.is_some() || given.is_some() || floors.is_some();
        self.summary.heights_guessed += usize::from(!is_told);
        let known = measured.map(|it| it.total_m);
        let known = known.or(given.map(|height| height as f32));
        let total = known.unwrap_or_else(|| match floors {
            Some(floors) => floors as f32 * STOREY_M + 1.0,
            None if area < 60.0 => 3.2,
            None if area < 400.0 => 4.5 + 2.0 * chance(seed, 1) as f32,
            None => 7.0 + 3.0 * chance(seed, 1) as f32,
        });
        let is_known = purposes::purpose_of(row) == ow_built::Purpose::House;
        let is_small = total <= HOUSE_MAX_HEIGHT_M && area <= HOUSE_MAX_AREA_M2;
        let is_house = is_small || is_known && total <= KNOWN_HOUSE_M && area <= KNOWN_HOUSE_M2;
        let simple_house = is_house && ring.len() <= HOUSE_MAX_CORNERS;
        // What the roof looks like from above is in the picture of the ground.
        let seen = self
            .scene
            .sample(middle.1.to_radians(), middle.0.to_radians(), 10.0)
            .filter(|(_, trust)| *trust > 0.5)
            .map(|(color, _)| color);
        let known = styles::Known {
            middle,
            seed,
            area_m2: area,
            high_m: total,
            is_house,
            is_flat: measured.map(|it| it.roof == Roof::Flat),
            seen,
        };
        let style = self.style_of(row, &known);
        let habit = styles::habit(style);
        let roof = match text(row, "roof_shape") {
            Some("gabled" | "gambrel" | "saltbox") => Roof::Gabled,
            Some("hipped" | "half_hipped" | "mansard") => Roof::Hipped,
            Some("pyramidal" | "dome" | "onion" | "cone") => Roof::Pyramid,
            Some(_) => Roof::Flat,
            None if let Some(measured) = measured => measured.roof,
            None if habit.is_some() => {
                let may_be_pitched = simple_house && area >= 40.0;
                habit.map_or(Roof::Flat, |habit| habit.roof(seed, may_be_pitched))
            }
            None if !is_small && chance(seed, 2) < FLAT_VILLAS => Roof::Flat,
            None if simple_house && area >= 40.0 => {
                if chance(seed, 2) < 0.55 {
                    Roof::Hipped
                } else {
                    Roof::Gabled
                }
            }
            None => Roof::Flat,
        };
        let has_roof = measured.is_some() || text(row, "roof_shape").is_some();
        self.summary.roofs_guessed += usize::from(!has_roof);
        let rise_m = measured.map(|it| it.rise_m).filter(|rise| *rise > 0.0);
        let rise = if roof == Roof::Flat {
            0.0
        } else if let Some(rise_m) = rise_m {
            rise_m.clamp(0.3, total * 0.6)
        } else {
            let short_side = if ring.len() == 4 {
                ring.iter()
                    .zip(ring.iter().cycle().skip(1))
                    .map(|(a, b)| self.metric.distance_m(*a, *b))
                    .fold(f64::INFINITY, f64::min)
            } else {
                // The widest wing of a house with several.
                area.sqrt() * WING_WIDTH_SHARE
            };
            let most_m = if is_small {
                HOUSE_ROOF_RISE_M
            } else {
                VILLA_ROOF_RISE_M
            };
            number(row, "roof_height")
                .map(|rise| rise as f32)
                .unwrap_or_else(|| match habit {
                    // The walls are left high enough for a door and a window.
                    Some(habit) => (short_side as f32 * habit.steep)
                        .min(most_m)
                        .min(total - LOWEST_WALL_M),
                    None => (short_side as f32 * 0.28).min(most_m),
                })
                .clamp(0.3, total * 0.6)
        };
        let base = lowest - FOUNDATION_M;
        // The height in the data is from the ground to the top of the roof.
        let wall = (highest - base) + (total - rise).max(2.0);

        let wall_color = text(row, "facade_color")
            .and_then(hex_color)
            .map(as_painted)
            .or_else(|| habit.and_then(|habit| habit.wall_color(seed)))
            .or_else(|| {
                let colors: &[[u8; 3]] = if is_house {
                    &HOUSE_COLORS
                } else {
                    &WALL_COLORS
                };
                colors
                    .get((chance(seed, 3) * colors.len() as f64) as usize)
                    .copied()
            })
            .unwrap_or([226, 216, 196]);
        let palette = habit
            .and_then(|habit| habit.roof_color(seed))
            .or_else(|| {
                let drawn = (chance(seed, 4) * ROOF_COLORS.len() as f64) as usize;
                ROOF_COLORS.get(drawn).copied()
            })
            .unwrap_or([120, 116, 112]);
        let roof_color = text(row, "roof_color")
            .and_then(hex_color)
            .unwrap_or_else(|| {
                // Lean more on what is seen from above for large roofs, which fill a pixel,
                // and less for a style whose roofs are all of one kind.
                match seen {
                    Some(seen) => {
                        let lean = match (style, area >= 400.0) {
                            // Tiles are red; the flat roofs behind their walls are not.
                            (_, true) if roof == Roof::Flat => 0.9,
                            (ow_built::Style::Spanish, _) => 0.2,
                            (_, true) => 0.75,
                            (_, false) => 0.45,
                        };
                        std::array::from_fn(|i| {
                            let own = f32::from(palette.get(i).copied().unwrap_or(120));
                            let photo = seen.get(i).copied().unwrap_or(own);
                            (own + (photo - own) * lean).round().clamp(0.0, 255.0) as u8
                        })
                    }
                    None => palette,
                }
            });
        if let Some(name) = primary_name(row)
            && self.is_told(row, &name)
            && (area >= 1_500.0 || total >= 25.0)
        {
            // Only the tallest carry their name far; the rest are read from
            // the street.
            let rank = if total >= 45.0 { 4 } else { 5 };
            self.labels.push(Label {
                point: point(middle),
                height_m: base + wall + rise,
                text: name,
                kind: LabelKind::Landmark,
                rank,
            });
        }
        Some(Sited {
            building: Building {
                footprint: ring.iter().map(|p| point(*p)).collect(),
                base_m: base,
                height_m: wall,
                roof,
                roof_height_m: rise,
                wall_color,
                roof_color,
                purpose: ow_built::Purpose::Other,
                style,
                ground_m: if highest - base > LEVEL_GROUND_M {
                    stands.iter().map(|stand| stand - base).collect()
                } else {
                    Vec::new()
                },
                courts: Vec::new(),
                stilts: None,
            },
            area_m2: area,
            centre: middle,
            is_measured: measured.is_some(),
            round: courts::Round::default(),
        })
    }

    /// The stretches of a railway that are on bridges, as shares of its
    /// length. The segments say so only of roads; the bridges themselves are
    /// drawn along the same track.
    fn rail_bridge_shares(&self, line: &[Position], length_m: f64) -> Vec<(f64, f64)> {
        let share = |at: Position| Some(self.metric.along_m(line, at)? / length_m.max(1e-6));
        let found = self
            .rail_bridges
            .iter()
            .filter_map(|(from, to)| {
                let (from, to) = (share(*from)?, share(*to)?);
                (from != to).then_some((from.min(to), from.max(to)))
            })
            .collect();
        apart(found)
    }

    /// Adds roads, railways and paths from transportation segment rows, once
    /// the infrastructure is in.
    pub fn add_segments(&mut self, rows: &[Row]) {
        // The longest named stretch of each road in each neighbourhood-sized
        // area carries the road's name.
        let mut named: HashMap<(String, TileId), (f64, Position, u8)> = HashMap::new();
        for row in rows {
            let Some(Shape::Lines(lines)) = shape(row) else {
                continue;
            };
            let class = text(row, "class").unwrap_or("");
            let subtype = text(row, "subtype").unwrap_or("");
            let (kind, width_m, name_rank): (RoadKind, f32, Option<u8>) = match (subtype, class) {
                ("rail", _) => (RoadKind::Rail, 3.0, None),
                ("road", "motorway") => (RoadKind::Motorway, 14.0, Some(4)),
                ("road", "trunk") => (RoadKind::Major, 13.0, Some(4)),
                ("road", "primary") => (RoadKind::Major, 12.0, Some(4)),
                ("road", "secondary") => (RoadKind::Minor, 10.5, Some(4)),
                ("road", "tertiary") => (RoadKind::Minor, 9.0, Some(5)),
                ("road", "residential" | "unclassified" | "living_street") => {
                    (RoadKind::Residential, 7.5, Some(5))
                }
                ("road", "service") => (RoadKind::Service, 4.0, None),
                ("road", "cycleway") => (RoadKind::Path, CYCLEWAY_WIDTH_M, None),
                ("road", "footway" | "path" | "pedestrian" | "steps" | "track" | "bridleway") => {
                    (RoadKind::Path, 2.0, None)
                }
                ("road", _) => (RoadKind::Service, 4.0, None),
                _ => {
                    self.summary.roads_in_source += lines.len();
                    self.summary.roads_left_out += lines.len();
                    continue;
                }
            };
            let Some(trains) = self.trains_on(kind, primary_name(row).as_deref()) else {
                self.summary.roads_in_source += lines.len();
                self.summary.roads_left_out += lines.len();
                continue;
            };
            let backwards = is_closed_to(row, "forward");
            let one_way = (backwards || is_closed_to(row, "backward"))
                && !matches!(kind, RoadKind::Rail | RoadKind::Path);
            let width_m = match (text(row, "subclass"), one_way) {
                (Some("link"), _) if kind != RoadKind::Path => width_m.min(LINK_WIDTH_M),
                (_, true) => match kind {
                    RoadKind::Major => ONE_WAY_MAJOR_WIDTH_M,
                    RoadKind::Minor => ONE_WAY_MINOR_WIDTH_M,
                    _ => width_m,
                },
                _ => width_m,
            };
            let street = primary_name(row).map(std::sync::Arc::<str>::from);
            let is_mall = subtype == "road" && class == "pedestrian";
            let shares = bridge_shares(row);
            let levels = level_shares(row);
            let tunnels = flagged_shares(row, "is_tunnel");
            let lines: Vec<Vec<Position>> = match kind {
                RoadKind::Rail => lines
                    .into_iter()
                    .flat_map(|line| self.above_ground(line, primary_name(row).as_deref()))
                    .collect(),
                _ => lines,
            };
            for mut line in lines {
                if line.len() < 2 || !line.iter().any(|p| self.within(*p)) {
                    continue;
                }
                self.summary.roads_in_source += 1;
                if !tunnels.is_empty() && self.is_kept_for_courts(kind, row, &line) {
                    continue;
                }
                if !tunnels.is_empty() && !tunnels::may_be_bored(kind) {
                    self.summary.roads_left_out += 1;
                    continue;
                }
                let length: f64 = line
                    .windows(2)
                    .map(|pair| match pair {
                        [a, b] => self.metric.distance_m(*a, *b),
                        _ => 0.0,
                    })
                    .sum();
                let shares = if kind == RoadKind::Rail {
                    self.rail_bridge_shares(&line, length)
                } else {
                    shares.clone()
                };
                if let (Some(rank), Some(name)) = (name_rank, primary_name(row)) {
                    let on_the_ground = shares.is_empty() && tunnels.is_empty();
                    if on_the_ground && kind != RoadKind::Motorway {
                        self.note_corners(&line, rank, &name);
                    }
                    let middle = line.get(line.len() / 2).copied().unwrap_or((0.0, 0.0));
                    let area_level = if rank <= 4 { 13 } else { 14 };
                    let area = TileId::containing(
                        area_level,
                        middle.1.to_radians(),
                        middle.0.to_radians(),
                    );
                    let entry = named.entry((name, area)).or_insert((0.0, middle, rank));
                    if length > entry.0 {
                        *entry = (length, middle, rank);
                    }
                }
                let on_pier = self.lies_on_pier(&line);
                // The pier is one deck, whatever stands on it.
                let mut bridges = Vec::new();
                for (from, to) in shares.iter().filter(|_| !on_pier) {
                    let (from_m, to_m) =
                        self.out_of_the_cut(&line, width_m, (from * length, to * length));
                    for (from_m, to_m, level) in levelled((from_m, to_m), &levels, length) {
                        let first = self.point_at(&mut line, from_m);
                        let last = self.point_at(&mut line, to_m);
                        if first < last {
                            bridges.push(Span {
                                first,
                                last,
                                from_m: 0.0,
                                to_m: 0.0,
                                level,
                            });
                        }
                    }
                }
                if backwards {
                    line.reverse();
                    let end = line.len() - 1;
                    bridges.reverse();
                    for span in &mut bridges {
                        (span.first, span.last) = (end - span.last, end - span.first);
                    }
                }
                let way = Way {
                    kind,
                    width_m,
                    points: line,
                    name: street.clone(),
                    on_pier,
                    one_way,
                    bridges,
                    trains,
                    round: None,
                    steps: class == "steps",
                };
                if tunnels.is_empty() {
                    if is_mall && !way.on_pier && way.bridges.is_empty() {
                        self.malls.push(way.points.clone());
                    }
                    self.ways.push(way);
                    continue;
                }
                let mut spans_m: Vec<(f64, f64)> = tunnels
                    .iter()
                    .map(|(from, to)| match backwards {
                        true => ((1.0 - to) * length, (1.0 - from) * length),
                        false => (from * length, to * length),
                    })
                    .collect();
                spans_m.sort_by(|a, b| a.0.total_cmp(&b.0));
                self.bored.push(tunnels::Bored {
                    way,
                    long_m: length,
                    spans_m,
                });
            }
        }
        self.find_crossroads();
        self.find_roundabouts();
        self.find_meetings();
        self.dig_tunnels();
        self.summary.roads = self.ways.len() + self.under.len();
        self.join_railways();
        self.run_trams();
        self.run_trains();
        self.bridge_dips();
        self.lead_onto_piers();
        self.raise_bridges();
        self.lay_boardwalks();
        self.lift_railways();
        self.clear_bridges();
        self.level_forks();
        self.ease_decks();
        self.level_forks();
        self.clear_footways();
        self.keep_under_decks();
        let mut names: Vec<_> = named.into_iter().collect();
        names.sort_by(|a, b| (&a.0.0, a.0.1).cmp(&(&b.0.0, b.0.1)));
        for ((name, _), (_, middle, rank)) in names {
            if self.within(middle) {
                self.labels.push(Label {
                    point: point(middle),
                    height_m: self.standing_m(middle),
                    text: name,
                    kind: LabelKind::Road,
                    rank,
                });
            }
        }
    }

    /// The place among a line's points of the one so far along it, in
    /// metres, put there when there is none.
    fn point_at(&self, line: &mut Vec<Position>, along_m: f64) -> usize {
        let mut gone_m = 0.0;
        for index in 1..line.len() {
            let (Some(a), Some(b)) = (line.get(index - 1).copied(), line.get(index).copied())
            else {
                break;
            };
            let step_m = self.metric.distance_m(a, b);
            if along_m <= gone_m + SAME_POINT_M {
                return index - 1;
            }
            if along_m < gone_m + step_m - SAME_POINT_M {
                let t = (along_m - gone_m) / step_m;
                line.insert(index, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
                return index;
            }
            gone_m += step_m;
        }
        line.len().saturating_sub(1)
    }

    /// A stretch of a line that is on a bridge over a cut, made longer where
    /// the map has it end part of the way down a side of the cut. It goes
    /// no further than the next point of the line, where another road may
    /// join. Both are in metres along the line.
    fn out_of_the_cut(
        &self,
        line: &[Position],
        width_m: f32,
        (from_m, to_m): (f64, f64),
    ) -> (f64, f64) {
        // Every point of the line, how far along it is.
        let mut gone_m = 0.0;
        let mut alongs = vec![(0.0, line.first().copied().unwrap_or((0.0, 0.0)))];
        for pair in line.windows(2) {
            let [a, b] = pair else { continue };
            gone_m += self.metric.distance_m(*a, *b);
            alongs.push((gone_m, *b));
        }
        let height_m = |along_m: f64| -> Option<f64> {
            alongs.windows(2).find_map(|pair| {
                let [(near_m, a), (far_m, b)] = pair else {
                    return None;
                };
                if !(*near_m..=*far_m).contains(&along_m) || far_m - near_m < SAME_POINT_M {
                    return None;
                }
                let t = (along_m - near_m) / (far_m - near_m);
                let at = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                Some(f64::from(self.beside_m(width_m, *a, *b, at)))
            })
        };
        // How steeply the way rises going outwards from an end.
        let rise = |at_m: f64, outward: f64| -> Option<f64> {
            Some((height_m(at_m + outward * CUT_STEP_M)? - height_m(at_m)?) / CUT_STEP_M)
        };
        let (before, after) = (rise(from_m, -1.0), rise(to_m, 1.0));
        // Off the end of the line nothing is known, and nothing is made of it.
        let falls = |rise: Option<f64>| rise.is_some_and(|rise| rise < 0.0);
        let grown = |start_m: f64, outward: f64| {
            let next_m = alongs
                .iter()
                .map(|(along_m, _)| (along_m - start_m) * outward)
                .filter(|away_m| *away_m > SAME_POINT_M)
                .fold(CUT_MOST_M, f64::min);
            let mut away_m = 0.0;
            while away_m + CUT_STEP_M <= next_m
                && rise(start_m + outward * away_m, outward).is_some_and(|rise| rise > CUT_SLOPE)
            {
                away_m += CUT_STEP_M;
            }
            start_m + outward * away_m
        };
        (
            if falls(after) {
                from_m
            } else {
                grown(from_m, -1.0)
            },
            if falls(before) {
                to_m
            } else {
                grown(to_m, 1.0)
            },
        )
    }

    /// Gives every bridge the heights of its two ends. An end that meets an
    /// ordinary road, or nothing, is at the height of the ground there.
    /// Where only bridges meet, the height is what evens out the slopes, so
    /// that a viaduct in many pieces is one deck.
    fn raise_bridges(&mut self) {
        // Cut the bridges where another one ends on them.
        let mut ends: BTreeSet<Meeting> = BTreeSet::new();
        for way in &self.ways {
            for span in &way.bridges {
                for index in [span.first, span.last] {
                    ends.extend(way.points.get(index).map(|at| meeting(*at)));
                }
            }
        }
        for way in &mut self.ways {
            let mut cut = Vec::new();
            for span in &way.bridges {
                let mut first = span.first;
                for index in span.first + 1..=span.last {
                    let joined = way
                        .points
                        .get(index)
                        .is_some_and(|at| ends.contains(&meeting(*at)));
                    if joined || index == span.last {
                        cut.push(Span {
                            first,
                            last: index,
                            ..*span
                        });
                        first = index;
                    }
                }
            }
            way.bridges = cut;
        }

        // What each end is tied to: the ground, or other ends some way off.
        let mut grounded: BTreeMap<Meeting, f64> = BTreeMap::new();
        let mut tied: BTreeMap<Meeting, Vec<(Meeting, f64)>> = BTreeMap::new();
        for way in &self.ways {
            for (index, pair) in way.points.windows(2).enumerate() {
                let [a, b] = pair else { continue };
                if way.is_bridge(index) {
                    continue;
                }
                for at in [a, b] {
                    if way.on_pier && ends.contains(&meeting(*at)) {
                        grounded.insert(meeting(*at), f64::from(PIER_DECK_M));
                    } else if ends.contains(&meeting(*at)) {
                        let height_m = f64::from(self.beside_m(way.width_m, *a, *b, *at));
                        let held = grounded.entry(meeting(*at)).or_insert(height_m);
                        *held = held.max(height_m);
                    }
                }
            }
            for span in &way.bridges {
                let Some(points) = way.points.get(span.first..=span.last) else {
                    continue;
                };
                let (Some(first), Some(last)) = (points.first(), points.last()) else {
                    continue;
                };
                let length_m = self.length_m(points).max(SAME_POINT_M);
                let (a, b) = (meeting(*first), meeting(*last));
                tied.entry(a).or_default().push((b, length_m));
                tied.entry(b).or_default().push((a, length_m));
            }
        }
        let place = |at: &Meeting| (at.0 as f64 / 1e7, at.1 as f64 / 1e7);
        for (at, others) in &tied {
            if others.len() == 1 {
                grounded
                    .entry(*at)
                    .or_insert_with(|| f64::from(self.ground_m(place(at))));
            }
        }
        let mut heights: BTreeMap<Meeting, f64> = tied
            .keys()
            .map(|at| {
                let ground_m = || f64::from(self.ground_m(place(at)));
                (*at, grounded.get(at).copied().unwrap_or_else(ground_m))
            })
            .collect();
        for _ in 0..DECK_ROUNDS {
            for (at, others) in &tied {
                if grounded.contains_key(at) {
                    continue;
                }
                let (mut sum, mut weight) = (0.0, 0.0);
                for (other, length_m) in others {
                    sum += heights.get(other).copied().unwrap_or(0.0) / length_m;
                    weight += 1.0 / length_m;
                }
                if weight > 0.0 {
                    heights.insert(*at, sum / weight);
                }
            }
        }
        for way in &mut self.ways {
            for span in &mut way.bridges {
                let height = |index: usize| {
                    let at = way.points.get(index).map(|at| meeting(*at))?;
                    heights.get(&at).map(|height_m| *height_m as f32)
                };
                span.from_m = height(span.first).unwrap_or(0.0);
                span.to_m = height(span.last).unwrap_or(0.0);
            }
        }
    }

    /// Has the boardwalks lie on the ground. The map calls one over a beach a
    /// bridge, but it has no railings, and one steps onto it anywhere.
    fn lay_boardwalks(&mut self) {
        let lies_low = |way: &Way, span: &Span| {
            let Some(points) = way.points.get(span.first..=span.last) else {
                return false;
            };
            let whole_m = self.length_m(points).max(SAME_POINT_M);
            let mut gone_m = 0.0;
            points.windows(2).all(|pair| {
                let &[a, b] = pair else { return true };
                let length_m = self.metric.distance_m(a, b);
                let steps = (length_m / BOARDWALK_STEP_M).ceil().max(1.0) as usize;
                let is_low = (0..=steps).all(|step| {
                    let t = step as f64 / steps as f64;
                    let at = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    let along = ((gone_m + length_m * t) / whole_m) as f32;
                    let deck_m = span.from_m + (span.to_m - span.from_m) * along;
                    deck_m - self.ground_m(at) < BOARDWALK_LOW_M
                });
                gone_m += length_m;
                is_low
            })
        };
        let boardwalks: Vec<usize> = self
            .ways
            .iter()
            .enumerate()
            .filter(|(_, way)| {
                let long_m: f64 = way
                    .bridges
                    .iter()
                    .filter_map(|span| way.points.get(span.first..=span.last))
                    .map(|points| self.length_m(points))
                    .sum();
                way.kind == RoadKind::Path
                    && long_m >= BOARDWALK_LONG_M
                    && way.bridges.iter().all(|span| lies_low(way, span))
            })
            .map(|(index, _)| index)
            .collect();
        for index in boardwalks {
            if let Some(way) = self.ways.get_mut(index) {
                way.bridges.clear();
            }
        }
    }

    /// Makes one track of the pieces the map has a railway in, so that a ramp
    /// may run on from one to the next. Where more than two pieces meet, at a
    /// set of points, they stay apart.
    fn join_railways(&mut self) {
        let mut met: BTreeMap<Meeting, usize> = BTreeMap::new();
        let mut ends: BTreeMap<Meeting, Vec<usize>> = BTreeMap::new();
        let mut tracks: BTreeMap<usize, Way> = BTreeMap::new();
        for (index, way) in self.ways.iter().enumerate() {
            if way.kind != RoadKind::Rail {
                continue;
            }
            for at in &way.points {
                *met.entry(meeting(*at)).or_default() += 1;
            }
            for at in [way.points.first(), way.points.last()]
                .into_iter()
                .flatten()
            {
                ends.entry(meeting(*at)).or_default().push(index);
            }
            tracks.insert(index, way.clone());
        }
        let mut joined = BTreeMap::new();
        while let Some((index, mut track)) = tracks.pop_first() {
            for _ in 0..2 {
                while let Some(end) = track.points.last().map(|at| meeting(*at)) {
                    if met.get(&end) != Some(&2) {
                        break;
                    }
                    let next = ends
                        .get(&end)
                        .into_iter()
                        .flatten()
                        .find(|next| {
                            tracks.get(next).is_some_and(|next| {
                                next.width_m == track.width_m
                                    && next.on_pier == track.on_pier
                                    && next.trains == track.trains
                            })
                        })
                        .and_then(|next| tracks.remove(next));
                    let Some(mut next) = next else { break };
                    if next.points.first().map(|at| meeting(*at)) != Some(end) {
                        next.turn_round();
                    }
                    let before = track.points.len().saturating_sub(1);
                    track.points.extend(next.points.iter().skip(1));
                    track.bridges.extend(next.bridges.iter().map(|span| Span {
                        first: span.first + before,
                        last: span.last + before,
                        ..*span
                    }));
                }
                // And then the other way, which also puts it back as it was.
                track.turn_round();
            }
            joined.insert(index, track);
        }
        let ways = std::mem::take(&mut self.ways);
        self.ways = ways
            .into_iter()
            .enumerate()
            .filter_map(|(index, way)| match way.kind {
                RoadKind::Rail => joined.remove(&index),
                _ => Some(way),
            })
            .collect();
    }

    /// Lifts the railway bridges that would lie on the roads under them. The
    /// map has such a bridge end where its deck does, and the banks and walls
    /// the track climbs on to reach it are not in the survey of the bare
    /// ground. So the track is given a ramp at each end.
    fn lift_railways(&mut self) {
        let tracks: Vec<(usize, &Way)> = self
            .ways
            .iter()
            .enumerate()
            .filter(|(_, way)| way.kind == RoadKind::Rail && !way.bridges.is_empty())
            .collect();
        let lines: Vec<&Way> = tracks.iter().map(|(_, way)| *way).collect();
        let near = self.roads_near(&lines);
        let lifted: Vec<(usize, Way)> = tracks
            .into_iter()
            .map(|(index, way)| (index, self.lifted(way, &near)))
            .collect();
        let decks: Vec<Vec<RailDeck>> =
            lifted.iter().map(|(_, way)| self.rail_decks(way)).collect();
        for (own, (index, way)) in lifted.into_iter().enumerate() {
            let beside: Vec<RailDeck> = decks
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != own)
                .flat_map(|(_, decks)| decks.iter().copied())
                .collect();
            let way = self.levelled(way, &beside);
            if let Some(old) = self.ways.get_mut(index) {
                *old = way;
            }
        }
    }

    /// How far along a way each of its points is, in metres.
    fn alongs(&self, way: &Way) -> Vec<f64> {
        let mut alongs = vec![0.0];
        for pair in way.points.windows(2) {
            let &[a, b] = pair else { continue };
            let gone_m = alongs.last().copied().unwrap_or(0.0);
            alongs.push(gone_m + self.metric.distance_m(a, b));
        }
        alongs
    }

    /// The straight stretches of a railway's bridges, with how high they are at both
    /// ends.
    fn rail_decks(&self, way: &Way) -> Vec<RailDeck> {
        let alongs = self.alongs(way);
        let mut decks = Vec::new();
        for span in &way.bridges {
            let along = |index: usize| alongs.get(index).copied().unwrap_or(0.0);
            let deck = Deck {
                from: (along(span.first), f64::from(span.from_m)),
                to: (along(span.last), f64::from(span.to_m)),
            };
            for index in span.first..span.last {
                let Some(&[a, b]) = way.points.get(index..index + 2) else {
                    continue;
                };
                decks.push(RailDeck {
                    from: self.metric.metres(a),
                    to: self.metric.metres(b),
                    heights_m: (deck.height_m(along(index)), deck.height_m(along(index + 1))),
                });
            }
        }
        decks
    }

    /// A railway whose bridges are as high as those of the track beside it, where that
    /// is higher: the two are on one structure, and a platform between them is level
    /// with both. Each was lifted by itself, over the roads as they lie under it.
    fn levelled(&self, mut way: Way, beside: &[RailDeck]) -> Way {
        let alongs = self.alongs(&way);
        let along = |index: usize| alongs.get(index).copied().unwrap_or(0.0);
        // Bridges that go on from one to the next are one, from ramp to ramp.
        let mut runs: Vec<Vec<Deck>> = Vec::new();
        for span in &way.bridges {
            let deck = Deck {
                from: (along(span.first), f64::from(span.from_m)),
                to: (along(span.last), f64::from(span.to_m)),
            };
            match runs.last_mut() {
                Some(run)
                    if run
                        .last()
                        .is_some_and(|last| deck.from.0 - last.to.0 < SAME_POINT_M) =>
                {
                    run.push(deck);
                }
                _ => runs.push(vec![deck]),
            }
        }
        let mut pieces: Vec<Deck> = Vec::new();
        let mut is_higher = false;
        for run in &runs {
            let (Some(first), Some(last)) = (run.first(), run.last()) else {
                continue;
            };
            let (begins_m, ends_m) = (first.from.0, last.to.0);
            for deck in run {
                let long_m = deck.to.0 - deck.from.0;
                let parts = (long_m / RAIL_LEVEL_EVERY_M).ceil().max(1.0);
                let height_m = |at_m: f64| {
                    let own_m = deck.height_m(at_m);
                    let to_foot_m = (at_m - begins_m).min(ends_m - at_m).max(0.0);
                    let share = (to_foot_m / RAIL_LEVEL_WITHIN_M).min(1.0);
                    let higher_m = self
                        .place_along(&way.points, &alongs, at_m)
                        .and_then(|(at, toward)| {
                            beside
                                .iter()
                                .filter_map(|other| other.height_beside_m(at, toward))
                                .reduce(f64::max)
                        })
                        .map_or(0.0, |other_m| (other_m - own_m).max(0.0));
                    own_m + higher_m * share
                };
                let mut part = 0.0;
                while part < parts {
                    let from_m = deck.from.0 + long_m * part / parts;
                    let to_m = deck.from.0 + long_m * (part + 1.0) / parts;
                    let heights_m = (height_m(from_m), height_m(to_m));
                    is_higher |= heights_m.1 > deck.height_m(to_m) + 0.01;
                    pieces.push(Deck {
                        from: (from_m, heights_m.0),
                        to: (to_m, heights_m.1),
                    });
                    part += 1.0;
                }
            }
        }
        if is_higher {
            way.bridges = self.spans(&mut way.points, &pieces);
        }
        way
    }

    /// Where a line is so far along it, in metres on the plan, and which way it goes
    /// there, one metre long.
    fn place_along(&self, line: &[Position], alongs: &[f64], at_m: f64) -> Option<(Plan, Plan)> {
        line.windows(2)
            .zip(alongs.windows(2))
            .find_map(|(pair, along)| {
                let (&[a, b], &[from_m, to_m]) = (pair, along) else {
                    return None;
                };
                let long_m = to_m - from_m;
                if at_m > to_m + SAME_POINT_M || long_m < 1e-6 {
                    return None;
                }
                let (a, b) = (self.metric.metres(a), self.metric.metres(b));
                let share = ((at_m - from_m) / long_m).clamp(0.0, 1.0);
                let toward = ((b.0 - a.0) / long_m, (b.1 - a.1) / long_m);
                let at = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
                Some((at, toward))
            })
    }

    /// Stretches of deck as the bridges of a line, with a point put into the line at both
    /// ends of each.
    fn spans(&self, line: &mut Vec<Position>, pieces: &[Deck]) -> Vec<Span> {
        pieces
            .iter()
            .map(|piece| Span {
                first: self.point_at(line, piece.from.0),
                last: self.point_at(line, piece.to.0),
                from_m: piece.from.1 as f32,
                to_m: piece.to.1 as f32,
                level: 1,
            })
            .filter(|span| span.first < span.last)
            .collect()
    }

    /// The stretches of road on the ground in each cell that one of the
    /// railways goes through, as the number of the road and of the stretch.
    fn roads_near(&self, tracks: &[&Way]) -> BTreeMap<Cell, Vec<(usize, usize)>> {
        let mut near: BTreeMap<Cell, Vec<(usize, usize)>> = tracks
            .iter()
            .flat_map(|track| track.points.windows(2))
            .flat_map(cells)
            .map(|cell| (cell, Vec::new()))
            .collect();
        for (index, road) in self.ways.iter().enumerate() {
            if matches!(road.kind, RoadKind::Rail | RoadKind::Path) || road.on_pier {
                continue;
            }
            for (number, pair) in road.points.windows(2).enumerate() {
                if road.is_bridge(number) {
                    continue;
                }
                for cell in cells(pair) {
                    if let Some(list) = near.get_mut(&cell) {
                        list.push((index, number));
                    }
                }
            }
        }
        near
    }

    /// The roads on the ground that a railway crosses: how far along it, how
    /// high the road is there and how wide it is, all in metres, in the
    /// order they come.
    fn crossed_by(
        &self,
        track: &Way,
        alongs: &[f64],
        near: &BTreeMap<Cell, Vec<(usize, usize)>>,
    ) -> Vec<(f64, f64, f64)> {
        let mut found = Vec::new();
        for (pair, along) in track.points.windows(2).zip(alongs.windows(2)) {
            let (&[c, d], &[near_m, far_m]) = (pair, along) else {
                continue;
            };
            let line = (self.metric.metres(c), self.metric.metres(d));
            // A stretch may be in more than one of the cells.
            let roads: BTreeSet<(usize, usize)> = cells(pair)
                .filter_map(|cell| near.get(&cell))
                .flatten()
                .copied()
                .collect();
            for (index, number) in roads {
                let Some(road) = self.ways.get(index) else {
                    continue;
                };
                let Some(&[a, b]) = road.points.get(number..number + 2) else {
                    continue;
                };
                let across = (self.metric.metres(a), self.metric.metres(b));
                let Some((share, other)) = crossing(line, across) else {
                    continue;
                };
                let at = (a.0 + (b.0 - a.0) * other, a.1 + (b.1 - a.1) * other);
                found.push((
                    near_m + (far_m - near_m) * share,
                    f64::from(self.beside_m(road.width_m, a, b, at)),
                    f64::from(road.width_m),
                ));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found
    }

    /// A railway with its bridges high enough over the roads they cross and
    /// a ramp up to each that had to be lifted.
    fn lifted(&self, track: &Way, near: &BTreeMap<Cell, Vec<(usize, usize)>>) -> Way {
        let alongs = self.alongs(track);
        let long_m = alongs.last().copied().unwrap_or(0.0);
        let roads = self.crossed_by(track, &alongs, near);
        let along = |index: usize| alongs.get(index).copied().unwrap_or(long_m);
        // Each deck and how much higher it has to be.
        let mut decks: Vec<(Deck, f64)> = track
            .bridges
            .iter()
            .map(|span| Deck {
                from: (along(span.first), f64::from(span.from_m)),
                to: (along(span.last), f64::from(span.to_m)),
            })
            .map(|deck| (deck, 0.0))
            .collect();
        // The nearest road the track crosses on the ground beyond an end:
        // the ramp is down before it.
        let clear_m = |from_m: f64, outward: f64| {
            roads
                .iter()
                .map(|(at_m, _, wide_m)| (at_m - from_m) * outward - wide_m * 0.5)
                .filter(|away_m| *away_m > 0.0)
                .fold(f64::INFINITY, f64::min)
        };
        let ground_m = |at_m: f64| {
            let mut line = track.points.clone();
            let index = self.point_at(&mut line, at_m);
            line.get(index)
                .map_or(0.0, |at| f64::from(self.ground_m(*at)))
        };
        // Each deck is lifted clear of the roads under it. Where the next road
        // is too near for a ramp to come down before it, the deck goes on
        // over that one too.
        let mut end_m = 0.0;
        for index in 0..decks.len() {
            let next_m = decks.get(index + 1).map_or(long_m, |(next, _)| next.from.0);
            let Some((deck, lift_m)) = decks.get_mut(index) else {
                continue;
            };
            for _ in 0..ROADS_MOST {
                let more_m = roads
                    .iter()
                    .filter(|(at_m, ..)| (deck.from.0..=deck.to.0).contains(at_m))
                    .map(|(at_m, road_m, _)| road_m + RAIL_OVER_ROAD_M - deck.height_m(*at_m))
                    .fold(0.0, f64::max);
                *lift_m += more_m;
                deck.from.1 += more_m;
                deck.to.1 += more_m;
                let ramp_m = *lift_m / RAIL_STEEPEST;
                let beyond = |from_m: f64, outward: f64| {
                    roads
                        .iter()
                        .map(|(at_m, _, wide_m)| ((at_m - from_m) * outward, wide_m * 0.5))
                        .filter(|(away_m, half_m)| away_m > half_m && away_m - half_m < ramp_m)
                        .map(|(away_m, half_m)| from_m + outward * (away_m + half_m))
                        .fold(None, |known: Option<f64>, at_m| {
                            Some(known.map_or(at_m, |known| {
                                if (at_m - known) * outward < 0.0 {
                                    at_m
                                } else {
                                    known
                                }
                            }))
                        })
                };
                let before = beyond(deck.from.0, -1.0).filter(|at_m| *at_m > end_m);
                let after = beyond(deck.to.0, 1.0).filter(|at_m| *at_m < next_m);
                if before.is_none() && after.is_none() {
                    break;
                }
                // It goes on level.
                if let Some(at_m) = before {
                    deck.from.0 = at_m;
                }
                if let Some(at_m) = after {
                    deck.to.0 = at_m;
                }
            }
            end_m = deck.to.0;
        }
        let mut pieces: Vec<Deck> = Vec::new();
        for (index, (deck, lift_m)) in decks.iter().enumerate() {
            let before = pieces.last().map(|last| last.to);
            if *lift_m > 0.0 || before.is_some_and(|(at_m, _)| at_m > deck.from.0) {
                let (start_m, _) = deck.from;
                let ramp_m = (lift_m / RAIL_RAMP_SLOPE).min(clear_m(start_m, -1.0));
                let foot_m = (start_m - ramp_m).max(0.0);
                let foot = match before {
                    Some(last) if last.0 >= foot_m => last,
                    _ => (foot_m, ground_m(foot_m)),
                };
                if start_m > foot.0 + SAME_POINT_M {
                    pieces.push(Deck {
                        from: foot,
                        to: deck.from,
                    });
                }
            }
            pieces.push(*deck);
            if *lift_m > 0.0 {
                let (end_m, _) = deck.to;
                let ramp_m = (lift_m / RAIL_RAMP_SLOPE).min(clear_m(end_m, 1.0));
                let foot_m = (end_m + ramp_m).min(long_m);
                let next_m = decks
                    .get(index + 1)
                    .map_or(f64::INFINITY, |(next, _)| next.from.0);
                // A deck that begins before the foot is gone straight on to.
                let foot = if foot_m < next_m {
                    (foot_m, ground_m(foot_m))
                } else {
                    decks
                        .get(index + 1)
                        .map_or((foot_m, ground_m(foot_m)), |(next, _)| next.from)
                };
                if foot.0 > end_m + SAME_POINT_M {
                    pieces.push(Deck {
                        from: deck.to,
                        to: foot,
                    });
                }
            }
        }
        let mut way = track.clone();
        way.bridges = self.spans(&mut way.points, &pieces);
        way
    }

    fn length_m(&self, line: &[Position]) -> f64 {
        line.windows(2)
            .map(|pair| match pair {
                [a, b] => self.metric.distance_m(*a, *b),
                _ => 0.0,
            })
            .sum()
    }

    /// Adds the names of cities and neighbourhoods from division rows.
    pub fn add_divisions(&mut self, rows: &[Row]) {
        for row in rows {
            let (Some(Shape::Point(position)), Some(name)) = (shape(row), primary_name(row)) else {
                continue;
            };
            if !self.within(position) {
                continue;
            }
            let population = number(row, "population").unwrap_or(0.0);
            let (kind, rank) = match (text(row, "subtype"), text(row, "class")) {
                (Some("locality"), Some("city")) if population >= 500_000.0 => (LabelKind::City, 0),
                (Some("locality"), Some("city" | "town")) => (LabelKind::City, 1),
                (Some("locality"), Some("hamlet" | "village")) => (LabelKind::Neighbourhood, 3),
                (Some("locality"), _) => (LabelKind::City, 2),
                (Some("macrohood"), _) => (LabelKind::Neighbourhood, 2),
                (Some("neighborhood"), _) => (LabelKind::Neighbourhood, 3),
                (Some("microhood"), _) => (LabelKind::Neighbourhood, 4),
                _ => continue,
            };
            self.labels.push(Label {
                point: point(position),
                height_m: self.ground_m(position),
                text: name,
                kind,
                rank,
            });
        }
    }

    /// Adds the places that people go into, from place rows. Call after
    /// the buildings and the roads. Each is put in the building it stands
    /// in, or the nearest within reach, with a door in the wall of that
    /// building nearest a road. A building takes one place: the first to
    /// claim it, those that sell something before all others, in the order
    /// of the rows. Then come the buildings that are halls by themselves.
    pub fn add_places(&mut self, rows: &[Row]) {
        let cell = |metres: (f64, f64)| {
            (
                (metres.0 / NEAR_CELL_M).floor() as i64,
                (metres.1 / NEAR_CELL_M).floor() as i64,
            )
        };
        // Buildings by every square their outline touches, and the points
        // of streets by the square they are in.
        let mut near_buildings: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
        for (index, sited) in self.buildings.iter().enumerate() {
            let mut squares: Vec<(i64, i64)> = sited
                .building
                .footprint
                .iter()
                .map(|p| cell(self.metric.metres((p.longitude_deg, p.latitude_deg))))
                .collect();
            squares.push(cell(self.metric.metres(sited.centre)));
            squares.sort_unstable();
            squares.dedup();
            for square in squares {
                near_buildings.entry(square).or_default().push(index);
            }
        }
        // Each point carries how much farther off it counts as being: a
        // back lane is where the bins go, not where the customers come in.
        let mut near_streets: BTreeMap<(i64, i64), Vec<StreetPoint>> = BTreeMap::new();
        for way in &self.ways {
            if matches!(
                way.kind,
                RoadKind::Motorway | RoadKind::Rail | RoadKind::Runway
            ) {
                continue;
            }
            let farther_m = if way.kind == RoadKind::Service {
                BACK_LANE_FARTHER_M
            } else {
                0.0
            };
            for pair in way.points.windows(2) {
                let (a, b) = (self.metric.metres(pair[0]), self.metric.metres(pair[1]));
                let steps = ((a.0 - b.0).hypot(a.1 - b.1) / 10.0).ceil().max(1.0) as usize;
                for step in 0..=steps {
                    let t = step as f64 / steps as f64;
                    let at = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    near_streets
                        .entry(cell(at))
                        .or_default()
                        .push((at.0, at.1, farther_m));
                }
            }
        }
        let around = |square: (i64, i64)| {
            (-1..=1).flat_map(move |dx| (-1..=1).map(move |dy| (square.0 + dx, square.1 + dy)))
        };

        let mut stations = Vec::new();
        let mut taken: BTreeSet<usize> = self.shopfronts.iter().map(|s| s.building).collect();
        // Whatever else the source has in a fire station is a part of that.
        let mut wanted: Vec<(usize, Position, Wanted)> = self
            .fire_stations
            .iter()
            .map(|station| (0, station.place, Wanted::Fire(None, Some(station.number))))
            .collect();
        for row in rows {
            let Some(Shape::Point(position)) = shape(row) else {
                continue;
            };
            if !self.within(position) {
                continue;
            }
            let Some(category) = column(row, "categories")
                .and_then(|categories| categories.get("primary"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            if let Some(kind) = ShopKind::from_category(category) {
                if kind == ShopKind::Fuel {
                    stations.push(position);
                }
                self.summary.places_in_source += 1;
                wanted.push((1, position, Wanted::Shop(kind)));
            } else if let Some((rank, hall)) = halls::of_category(category) {
                wanted.push((rank + 2, position, Wanted::Hall(hall, None)));
            }
        }
        // A building says better what it is than a place somewhere in it.
        for (index, hall) in &self.halls {
            if let Some(sited) = self.buildings.get(*index) {
                wanted.push(match hall {
                    Hall::FireStation => (0, sited.centre, Wanted::Fire(Some(*index), None)),
                    _ => (2, sited.centre, Wanted::Hall(*hall, Some(*index))),
                });
            }
        }
        wanted.sort_by_key(|(rank, ..)| *rank);
        let mut fire_stations: Vec<(f64, f64)> = Vec::new();
        for (_, position, what) in wanted {
            let here = self.metric.metres(position);
            let is_told_again =
                |at: &(f64, f64)| (at.0 - here.0).hypot(at.1 - here.1) < halls::SAME_STATION_M;
            if matches!(what, Wanted::Fire(..)) && fire_stations.iter().any(is_told_again) {
                continue;
            }
            let (smallest_m2, lowest_m, reach_m) = match what {
                Wanted::Shop(_) => (SMALLEST_SHOP_M2, LOWEST_SHOP_WALL_M, PLACE_REACH_M),
                Wanted::Hall(..) => (halls::SMALLEST_M2, halls::LOWEST_WALL_M, halls::REACH_M),
                Wanted::Fire(..) => (halls::SMALLEST_M2, 0.0, halls::FIRE_REACH_M),
            };
            let may = |index: &usize| {
                let sited = &self.buildings[*index];
                let is_home = matches!(what, Wanted::Hall(..)) && self.homes.contains(index);
                !taken.contains(index)
                    && sited.area_m2 >= smallest_m2
                    && sited.building.height_m >= lowest_m
                    && !is_home
            };
            // The building it is in, or the nearest wall within reach.
            let mut best: Option<(f64, usize)> = None;
            let own = match what {
                Wanted::Hall(_, own) | Wanted::Fire(own, _) => own,
                Wanted::Shop(_) => None,
            };
            let near = around(cell(here))
                .filter_map(|s| near_buildings.get(&s))
                .flatten()
                .copied();
            let candidates: Vec<usize> = own.map_or_else(|| near.collect(), |own| vec![own]);
            for index in candidates.iter().filter(|index| may(index)) {
                let sited = &self.buildings[*index];
                let ring: Vec<Position> = sited
                    .building
                    .footprint
                    .iter()
                    .map(|p| (p.longitude_deg, p.latitude_deg))
                    .collect();
                let distance = if own.is_some() || inside(&ring, position) {
                    0.0
                } else {
                    (0..ring.len())
                        .map(|i| {
                            to_stretch(
                                here,
                                self.metric.metres(ring[i]),
                                self.metric.metres(ring[(i + 1) % ring.len()]),
                            )
                            .0
                        })
                        .fold(f64::MAX, f64::min)
                };
                if distance <= reach_m && best.is_none_or(|(d, _)| distance < d) {
                    best = Some((distance, *index));
                }
            }
            let Some((_, index)) = best else {
                continue;
            };
            // The door goes in the wall nearest a street, as near the
            // place's own point as the wall allows.
            let footprint = &self.buildings[index].building.footprint;
            let corner = |i: usize| {
                let p = footprint[i % footprint.len()];
                self.metric.metres((p.longitude_deg, p.latitude_deg))
            };
            let along_of = |wall_m: f64| match what {
                Wanted::Shop(_) => Some((0.15, 0.85)),
                Wanted::Hall(..) => Some(halls::DOOR_ALONG),
                Wanted::Fire(..) => halls::fire_door_along(wall_m),
            };
            let mut fronts: Vec<(f64, u16, [f64; 2])> = Vec::new();
            let mut door: Option<(f64, u16, f32)> = None;
            for edge in 0..footprint.len() {
                let (a, b) = (corner(edge), corner(edge + 1));
                let wall_m = (a.0 - b.0).hypot(a.1 - b.1);
                let Some((first, last)) = along_of(wall_m) else {
                    continue;
                };
                // Nobody looks for the door of a shop in a courtyard.
                let looks_out = self.buildings[index].building.looks_out(edge);
                if wall_m < SHORTEST_DOOR_WALL_M || !looks_out {
                    continue;
                }
                let middle = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                let to_street = around(cell(middle))
                    .filter_map(|s| near_streets.get(&s))
                    .flatten()
                    .map(|p| (p.0 - middle.0).hypot(p.1 - middle.1) + p.2)
                    .fold(f64::MAX, f64::min);
                if matches!(what, Wanted::Fire(..)) {
                    fronts.push((to_street, edge as u16, [first, last]));
                }
                if door.is_none_or(|(d, _, _)| to_street < d) {
                    let along = to_stretch(here, a, b).1.clamp(first, last);
                    door = Some((to_street, edge as u16, along as f32));
                }
            }
            if let Wanted::Fire(_, number) = what {
                let seed = number.unwrap_or(seed_of(position) as u32);
                if let Some((front, high_m)) = self.fire_front(index, fronts, seed) {
                    self.buildings[index].building.height_m = high_m;
                    self.shopfronts.push(front);
                    self.summary.halls += 1;
                    fire_stations.push(here);
                    taken.insert(index);
                }
                continue;
            }
            let Some((_, edge, along)) = door else {
                continue;
            };
            let (a, b) = (
                footprint[usize::from(edge)],
                footprint[(usize::from(edge) + 1) % footprint.len()],
            );
            let t = f64::from(along);
            let at = (
                a.longitude_deg + (b.longitude_deg - a.longitude_deg) * t,
                a.latitude_deg + (b.latitude_deg - a.latitude_deg) * t,
            );
            let building = &self.buildings[index].building;
            let (kind, floor_m) = match what {
                Wanted::Fire(..) => continue,
                Wanted::Shop(kind) => (kind.index(), self.shop_floor_m(building, (a, b), at)),
                Wanted::Hall(hall, _) => {
                    let Some((size, floor_m)) = self.hall_room(hall, building, (a, b), at) else {
                        continue;
                    };
                    self.summary.halls += 1;
                    (hall.kind(size), floor_m)
                }
            };
            taken.insert(index);
            self.shopfronts.push(Shopfront {
                building: index,
                edge,
                along,
                floor_m,
                kind,
                seed: seed_of(position) as u32,
            });
        }
        self.summary.places = self.shopfronts.len() - self.summary.halls;
        self.add_pumps(&stations);
    }

    /// How high the floor of a shop is whose door is at `at` in the wall from
    /// one corner of its building to the next: over all the ground its room
    /// covers, but no more steps up from the door than people walk.
    fn shop_floor_m(&self, building: &Building, wall: (GeoPoint, GeoPoint), at: Position) -> f32 {
        let door_m = self.standing_m(at).max(building.base_m);
        let metres = |corner: &GeoPoint| {
            self.metric
                .metres((corner.longitude_deg, corner.latitude_deg))
        };
        let (from, to) = (metres(&wall.0), metres(&wall.1));
        let corners: Vec<(f64, f64)> = building.footprint.iter().map(metres).collect();
        // The inside is to the left of a wall when the corners run
        // counter-clockwise, and to the right otherwise.
        let side = signed_area_m2(&corners).signum();
        let inward = ((from.1 - to.1) * side, (to.0 - from.0) * side);
        let highest_m = room_places(building, point(at), inward.0.atan2(inward.1))
            .iter()
            .map(|place| self.standing_m((place.longitude_deg, place.latitude_deg)))
            .fold(door_m, f32::max);
        // Room for the doorway under the roof.
        let under_roof_m = building.base_m + building.height_m - DOOR_HEIGHT_M as f32 - 0.5;
        highest_m
            .min(door_m + SHOP_RISES_M)
            .min(under_roof_m.max(door_m))
    }

    /// Adds the names of peaks from land rows.
    pub fn add_land(&mut self, rows: &[Row]) {
        for row in rows {
            if text(row, "class") != Some("peak") {
                continue;
            }
            let (Some(Shape::Point(position)), Some(name)) = (shape(row), primary_name(row)) else {
                continue;
            };
            if self.within(position) {
                self.labels.push(Label {
                    point: point(position),
                    height_m: self.ground_m(position),
                    text: name,
                    kind: LabelKind::Peak,
                    rank: 3,
                });
            }
        }
    }

    /// Plants trees along the streets, and where the picture of the ground is
    /// dark green, near buildings, and clear of roofs and roads. Call after the buildings
    /// and roads are in.
    pub fn plant_trees(&mut self) {
        // Not before: the doors of shops go by the lines of the streets.
        self.widen_malls();
        let west = self.bounds.west_rad.to_degrees();
        let south = self.bounds.south_rad.to_degrees();
        let width_m = (self.bounds.east_rad - self.bounds.west_rad).to_degrees()
            * self.metric.east_m_per_degree;
        let height_m =
            (self.bounds.north_rad - self.bounds.south_rad).to_degrees() * METRES_PER_DEGREE;
        let east_per_m = 1.0 / self.metric.east_m_per_degree;
        let north_per_m = 1.0 / METRES_PER_DEGREE;
        let cell_of = |position: Position, size: f64| -> (i64, i64) {
            (
                ((position.0 - west) / east_per_m / size).floor() as i64,
                ((position.1 - south) / north_per_m / size).floor() as i64,
            )
        };

        let mut town: HashSet<(i64, i64)> = HashSet::new();
        // One bit for each cell of the region, so that a region the size
        // of a city costs megabytes here and not gigabytes.
        let mut taken = CellSet::new(
            (width_m / KEEP_CLEAR_CELL_M).ceil() as i64 + 1,
            (height_m / KEEP_CLEAR_CELL_M).ceil() as i64 + 1,
        );
        let mut rings = self.waters.clone();
        rings.extend(self.car_park_outlines().cloned());
        for sited in &self.buildings {
            town.insert(cell_of(sited.centre, TOWN_CELL_M));
            let footprint = sited.building.footprint.iter();
            rings.push(
                footprint
                    .map(|p| (p.longitude_deg, p.latitude_deg))
                    .collect(),
            );
        }
        rings.extend(self.aprons());
        for ring in &rings {
            let cells: Vec<(i64, i64)> = ring
                .iter()
                .map(|p| cell_of(*p, KEEP_CLEAR_CELL_M))
                .collect();
            let (x0, x1) = cells
                .iter()
                .fold((i64::MAX, i64::MIN), |r, c| (r.0.min(c.0), r.1.max(c.0)));
            let (y0, y1) = cells
                .iter()
                .fold((i64::MAX, i64::MIN), |r, c| (r.0.min(c.1), r.1.max(c.1)));
            for y in y0 - 1..=y1 + 1 {
                for x in x0 - 1..=x1 + 1 {
                    let middle = (
                        west + (x as f64 + 0.5) * KEEP_CLEAR_CELL_M * east_per_m,
                        south + (y as f64 + 0.5) * KEEP_CLEAR_CELL_M * north_per_m,
                    );
                    if inside(ring, middle) || cells.contains(&(x, y)) {
                        taken.insert(x, y);
                    }
                }
            }
        }
        self.find_medians(&taken);
        self.plant_islands();
        self.line_streets(&taken, &town);
        self.street_trees.append(&mut self.median_trees);
        self.street_trees.append(&mut self.mall_trees);
        let ways = self
            .ways
            .iter()
            .map(|way| (way.points.clone(), f64::from(way.width_m) / 2.0))
            .chain(self.airfield_edges().map(|edge| (edge, TREELESS_M)));
        for (points, clear_m) in ways {
            let reach = (clear_m / KEEP_CLEAR_CELL_M).ceil() as i64;
            for pair in points.windows(2) {
                let [a, b] = pair else { continue };
                let steps = (self.metric.distance_m(*a, *b) / KEEP_CLEAR_CELL_M)
                    .ceil()
                    .max(1.0) as i64;
                for step in 0..=steps {
                    let t = step as f64 / steps as f64;
                    let (x, y) = cell_of(
                        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t),
                        KEEP_CLEAR_CELL_M,
                    );
                    for dy in -reach..=reach {
                        for dx in -reach..=reach {
                            taken.insert(x + dx, y + dy);
                        }
                    }
                }
            }
        }

        if self.survey.is_some() {
            self.plant_measured(&taken);
            self.count_trees();
            return;
        }
        let columns = (width_m / TREE_GRID_M) as i64;
        let rows = (height_m / TREE_GRID_M) as i64;
        for row in 0..rows {
            for column in 0..columns {
                let seed = (column as u64) << 32 | row as u64;
                if chance(seed, 10) > TREE_SHARE {
                    continue;
                }
                let position = (
                    west + (column as f64 + chance(seed, 11)) * TREE_GRID_M * east_per_m,
                    south + (row as f64 + chance(seed, 12)) * TREE_GRID_M * north_per_m,
                );
                let (tx, ty) = cell_of(position, TOWN_CELL_M);
                let in_town =
                    (-1..=1).any(|dy| (-1..=1).any(|dx| town.contains(&(tx + dx, ty + dy))));
                let (kx, ky) = cell_of(position, KEEP_CLEAR_CELL_M);
                if !in_town || taken.contains(kx, ky) {
                    continue;
                }
                let ground = self.ground_m(position);
                if ground < TREE_MIN_GROUND_M {
                    continue;
                }
                let Some(([red, green, blue], trust)) =
                    self.scene
                        .sample(position.1.to_radians(), position.0.to_radians(), 10.0)
                else {
                    continue;
                };
                let greenness = green - (red + blue) / 2.0;
                let brightness = (red + green + blue) / 3.0;
                if trust < 0.5 || greenness < 5.0 || brightness > 105.0 {
                    continue;
                }
                let species = self.species_at(&Planted::Gardens, position, chance(seed, 13));
                self.trees.push(Tree {
                    point: point(position),
                    base_m: ground - TREE_TRUNK_IN_M,
                    height_m: species.height_m(chance(seed, 14)) as f32,
                    crown_radius_m: species.crown_m(chance(seed, 15)) as f32,
                    species,
                });
            }
        }
        self.count_trees();
    }

    fn count_trees(&mut self) {
        self.summary.medians = self.medians.len();
        self.summary.trees = self.trees.len() + self.street_trees.len();
    }

    /// The index of the built layer: the finest level covers the region in
    /// whole families of four, and each coarser level holds their parents.
    pub fn index(&self, attribution: &str) -> TilesetIndex {
        let mut index = TilesetIndex::new("built", "base", INDEX_SAMPLES, attribution);
        for (level, (x0, y0, x1, y1)) in self.ranges() {
            index.add_range(level, x0, y0, x1, y1);
        }
        index
    }

    fn ranges(&self) -> Vec<(u8, (u32, u32, u32, u32))> {
        let mut ranges = Vec::new();
        let (mut x0, mut y0, mut x1, mut y1) = TileId::range_covering(COARSEST_LEVEL, &self.bounds);
        ranges.push((COARSEST_LEVEL, (x0, y0, x1, y1)));
        for level in COARSEST_LEVEL + 1..=FINEST_LEVEL {
            (x0, y0, x1, y1) = (x0 * 2, y0 * 2, x1 * 2 + 1, y1 * 2 + 1);
            ranges.push((level, (x0, y0, x1, y1)));
        }
        ranges
    }

    /// The height of a road at a place on the stretch from `a` to `b`, in
    /// metres. A road is flat across its width while the ground is not, so
    /// it lies half way up to the highest there is under it.
    fn beside_m(&self, width_m: f32, a: Position, b: Position, at: Position) -> f32 {
        let (bx, by) = self.metric.metres(b);
        let (ax, ay) = self.metric.metres(a);
        let (dx, dy) = (bx - ax, by - ay);
        let span = dx.hypot(dy).max(1.0e-6);
        let half = f64::from(width_m) / 2.0;
        let side = (
            -dy / span * half / self.metric.east_m_per_degree,
            dx / span * half / METRES_PER_DEGREE,
        );
        let centre = self.ground_m(at);
        let highest = ROAD_LOOKS
            .iter()
            .map(|out| self.ground_m((at.0 + side.0 * out, at.1 + side.1 * out)))
            .fold(centre, f32::max);
        (centre + highest) / 2.0
    }

    /// Lays a way with no bridge on the ground from edge to edge: the points of a piece of it,
    /// with as many more between them as it takes to follow the ground, and how it leans to its
    /// left at each, as metres up for each metre across.
    fn lie_on_the_ground(
        &self,
        piece: &[LaidPoint],
        width_m: f32,
        lays: Lays,
    ) -> (Vec<RoadPoint>, Vec<f32>) {
        let mut points = Vec::with_capacity(piece.len());
        let mut leans = Vec::with_capacity(piece.len());
        let mut put = |lies: Lies| {
            points.push(RoadPoint {
                point: point(lies.at),
                height_m: lies.height_m,
            });
            leans.push(lies.lean);
        };
        let mut last: Option<Lies> = None;
        // To the left of the way it runs, half as far as it is wide.
        let half_m = f64::from(width_m) * 0.5;
        let left_of = |(east, north): (f64, f64)| {
            let share = half_m / east.hypot(north).max(SAME_POINT_M);
            (-north * share, east * share)
        };
        for (index, pair) in piece.windows(2).enumerate() {
            let [a, b] = pair else { continue };
            let (from, to) = (self.metric.metres(a.at), self.metric.metres(b.at));
            let way = (to.0 - from.0, to.1 - from.1);
            let long_m = way.0.hypot(way.1);
            let left = left_of(way);
            let lies = |place: Position| self.lies(place, left, width_m, lays);
            let first = last.unwrap_or_else(|| lies(a.at));
            if last.is_none() {
                put(first);
            }
            // At a bend its edges are on the line between the two ways.
            let turned = piece.get(index + 2).map(|next| {
                let next = self.metric.metres(next.at);
                let left_then = left_of((next.0 - to.0, next.1 - to.1));
                left_of((left.1 + left_then.1, -(left.0 + left_then.0)))
            });
            let end = self.lies(b.at, turned.unwrap_or(left), width_m, lays);
            self.follow((&lies, lays), (first, end), long_m, &mut put);
            put(end);
            last = Some(end);
        }
        if leans.iter().all(|lean| lean.abs() < lays.leans_from()) {
            leans.clear();
        }
        (points, leans)
    }

    /// How a way lies at a place, with half its width to the left in metres.
    fn lies(&self, at: Position, left: (f64, f64), width_m: f32, lays: Lays) -> Lies {
        let here = self.metric.metres(at);
        let edge_m = |side: f64| {
            let edge = (here.0 + left.0 * side, here.1 + left.1 * side);
            self.ground_m(self.metric.position(edge))
        };
        let (left_m, right_m) = (edge_m(1.0), edge_m(-1.0));
        if lays == Lays::Street {
            let lean = (left_m - right_m) / width_m;
            let lean = lean.clamp(-STREET_LEANS_MOST, STREET_LEANS_MOST);
            // How high the middle has to be for each place across it to be over the ground.
            let highest_m = STREET_LOOKS
                .iter()
                .map(|side| edge_m(*side) - lean * width_m * 0.5 * *side as f32)
                .fold(f32::MIN, f32::max);
            return Lies {
                at,
                height_m: self.ground_m(at).max(highest_m - STREET_UNDER_M),
                lean,
            };
        }
        Lies {
            at,
            // Over a hollow it lies on its edges, over a hump on its middle.
            height_m: self.ground_m(at).max((left_m + right_m) * 0.5),
            lean: ((left_m - right_m) / width_m).clamp(-LEANS_MOST, LEANS_MOST),
        }
    }

    /// Puts what points a way needs between two so that it follows the ground.
    fn follow(
        &self,
        (lies, lays): (&dyn Fn(Position) -> Lies, Lays),
        (a, b): (Lies, Lies),
        long_m: f64,
        put: &mut dyn FnMut(Lies),
    ) {
        if long_m < lays.step_least_m() * 2.0 {
            return;
        }
        let at = |share: f64| {
            (
                a.at.0 + (b.at.0 - a.at.0) * share,
                a.at.1 + (b.at.1 - a.at.1) * share,
            )
        };
        let is_off = [0.25, 0.5, 0.75].into_iter().any(|share| {
            let here = lies(at(share));
            let mix = |a: f32, b: f32| a + (b - a) * share as f32;
            lays.needs(here.height_m - mix(a.height_m, b.height_m))
        });
        if is_off {
            let middle = lies(at(0.5));
            self.follow((lies, lays), (a, middle), long_m * 0.5, put);
            put(middle);
            self.follow((lies, lays), (middle, b), long_m * 0.5, put);
        }
    }

    /// A road as points with heights, no further apart than the road step.
    fn laid(&self, way: &Way, tolerance_m: f64) -> Vec<LaidPoint> {
        let mut laid = Vec::new();
        let mut from = 0;
        for span in &way.bridges {
            self.lay(way, (from, span.first), None, tolerance_m, &mut laid);
            self.lay(
                way,
                (span.first, span.last),
                Some(span),
                tolerance_m,
                &mut laid,
            );
            from = span.last;
        }
        let end = way.points.len().saturating_sub(1);
        self.lay(way, (from, end), None, tolerance_m, &mut laid);
        laid
    }

    /// Lays the part of a road between two of its points, on the ground or
    /// on a bridge, after what is laid of it already.
    fn lay(
        &self,
        way: &Way,
        (first, last): (usize, usize),
        bridge: Option<&Span>,
        tolerance_m: f64,
        laid: &mut Vec<LaidPoint>,
    ) {
        let Some(part) = way.points.get(first..=last).filter(|part| part.len() >= 2) else {
            return;
        };
        let line = if tolerance_m > 0.0 {
            simplify(&self.metric, part, tolerance_m)
        } else if matches!(way.kind, RoadKind::Path | RoadKind::Service) && bridge.is_none() {
            rounded(&self.metric, part)
        } else {
            part.to_vec()
        };
        let whole_m = self.length_m(&line).max(SAME_POINT_M);
        let mut gone_m = 0.0;
        // Where this part goes on from another the point they share is laid
        // once, on the bridge if either is one.
        let mut shared = laid.pop();
        for pair in line.windows(2) {
            let [a, b] = pair else { continue };
            let length = self.metric.distance_m(*a, *b);
            let steps = if tolerance_m > 0.0 {
                1
            } else {
                (length / ROAD_STEP_M).ceil().max(1.0) as usize
            };
            for step in usize::from(gone_m > 0.0)..=steps {
                let t = step as f64 / steps as f64;
                let at = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                let height_m = match bridge {
                    Some(span) => {
                        let along = ((gone_m + length * t) / whole_m) as f32;
                        let deck_m = span.from_m + (span.to_m - span.from_m) * along;
                        deck_m.max(self.ground_m(at))
                    }
                    None if way.on_pier => self.ground_m(at).max(PIER_DECK_M),
                    None => self.beside_m(way.width_m, *a, *b, at),
                };
                let before_m = shared.take().map_or(height_m, |point: LaidPoint| {
                    if bridge.is_some() {
                        height_m
                    } else {
                        point.height_m
                    }
                });
                laid.push(LaidPoint {
                    at,
                    height_m: before_m,
                    on_bridge: bridge.is_some(),
                });
            }
            gone_m += length.max(SAME_POINT_M * 0.01);
        }
    }

    /// The rows of tiles of one level, in bands small enough to hold in
    /// memory one at a time. Together they are the whole level.
    pub fn bands(&self, level: u8) -> Vec<RangeInclusive<u32>> {
        self.ranges()
            .into_iter()
            .filter(|(of, _)| *of == level)
            .flat_map(|(_, (x0, y0, x1, y1))| split_rows(y0..=y1, x1 - x0 + 1))
            .collect()
    }

    /// Builds the tiles of one level that lie in some of its rows. Tiles
    /// with nothing in them are included, empty, because the index promises
    /// every tile in its range.
    pub fn tiles(&self, level: u8, rows: &RangeInclusive<u32>) -> Vec<BuiltTile> {
        let mut tiles: BTreeMap<TileId, BuiltTile> = BTreeMap::new();
        if let Some((_, (x0, y0, x1, y1))) = self.ranges().into_iter().find(|(l, _)| *l == level) {
            for y in y0.max(*rows.start())..=y1.min(*rows.end()) {
                for x in x0..=x1 {
                    if let Some(id) = TileId::new(level, x, y) {
                        tiles.insert(id, BuiltTile::empty(id));
                    }
                }
            }
        }
        let tile_of = |position: Position| {
            TileId::containing(level, position.1.to_radians(), position.0.to_radians())
        };
        let steps_up = FINEST_LEVEL.saturating_sub(level);

        // Buildings: every one near by, only the large or tall from afar,
        // and without roof shapes once they are too small to see.
        let (smallest_m2, or_taller_m, most) = match steps_up {
            0 => (0.0, 0.0, usize::MAX),
            1 => (0.0, 0.0, 2_200),
            2 => (150.0, 12.0, 1_200),
            3 => (600.0, 25.0, 900),
            _ => (2_500.0, 50.0, 600),
        };
        let is_seen =
            |sited: &Sited| sited.area_m2 >= smallest_m2 || sited.building.height_m >= or_taller_m;
        // Where a city is dense even those are too many for a browser: the rest of a tile's stay
        // away until they are near.
        let mut in_tile: HashMap<TileId, Vec<(f64, usize)>> = HashMap::new();
        if most < usize::MAX {
            for (number, sited) in self.buildings.iter().enumerate() {
                let id = tile_of(sited.centre);
                if is_seen(sited) && tiles.contains_key(&id) {
                    let higher = 1.0 + f64::from(sited.building.height_m / or_taller_m.max(TALL_M));
                    let list = in_tile.entry(id).or_default();
                    list.push((sited.area_m2 * higher, number));
                }
            }
        }
        let left_out = too_many(in_tile.into_values(), most);
        // Where each building went, for the places in them.
        let mut placed: BTreeMap<usize, (TileId, u32)> = BTreeMap::new();
        for (number, sited) in self.buildings.iter().enumerate() {
            let building = &sited.building;
            if !is_seen(sited) || left_out.contains(&number) {
                continue;
            }
            let Some(tile) = tiles.get_mut(&tile_of(sited.centre)) else {
                continue;
            };
            placed.insert(number, (tile.id, tile.buildings.len() as u32));
            let mut building = building.clone();
            if steps_up >= 1 {
                // From this far a roof's shape cannot be made out.
                if building.roof == Roof::Deck {
                    if steps_up > PILES_LOST_AFTER_LEVELS {
                        building.roof_height_m = 0.0;
                    }
                } else {
                    building.height_m += building.roof_height_m / 2.0;
                    building.roof = Roof::Flat;
                    building.roof_height_m = 0.0;
                }
                let ring: Vec<Position> = building
                    .footprint
                    .iter()
                    .map(|p| (p.longitude_deg, p.latitude_deg))
                    .collect();
                let filled = sited.round.filled(steps_up);
                if filled.is_none() && !building.courts.is_empty() {
                    // Its courts are to be seen from here. They are cut into the outline as it is.
                    tile.buildings.push(building);
                    continue;
                }
                building.courts.clear();
                let ring = filled.map_or(ring, <[Position]>::to_vec);
                let simpler = simplify(&self.metric, &ring, 2.0 * f64::from(steps_up));
                if simpler.len() >= 3 {
                    building.footprint = simpler.iter().map(|p| point(*p)).collect();
                }
            }
            tile.buildings.push(building);
        }

        // What stands along the streets is drawn only from near by.
        if steps_up == 0 {
            for thing in &self.standing {
                let at = (thing.point.longitude_deg, thing.point.latitude_deg);
                if let Some(tile) = tiles.get_mut(&tile_of(at)) {
                    tile.standing.push(*thing);
                }
            }
            self.lay_barriers(&mut tiles, &tile_of);
            self.lay_crossroads(&mut tiles, &tile_of);
        }
        if steps_up <= STRIPS_LOST_AFTER_LEVELS {
            self.lay_car_parks(&mut tiles, &tile_of, steps_up == 0);
            if steps_up == 0 {
                self.lay_afloat(&mut tiles, &tile_of);
            }
        }

        // Roads: fewer kinds and straighter lines from afar.
        let tolerance_m = match steps_up {
            0 => 0.0,
            1 => 2.0,
            2 => 5.0,
            3 => 10.0,
            _ => 20.0,
        };
        let tile_degrees = 180.0 / f64::from(1_u32 << level);
        let under = self.under.iter().map(|under| (&under.way, Some(under)));
        for (way, under) in self.ways.iter().map(|way| (way, None)).chain(under) {
            let kept = match steps_up {
                0 => true,
                1 => !matches!(way.kind, RoadKind::Path | RoadKind::Service),
                2 => matches!(
                    way.kind,
                    RoadKind::Motorway | RoadKind::Major | RoadKind::Minor | RoadKind::Rail
                ),
                3 => matches!(way.kind, RoadKind::Motorway | RoadKind::Major),
                _ => way.kind == RoadKind::Motorway,
            };
            if !kept || !reaches_rows(way, level, rows) {
                continue;
            }
            let laid = match under {
                Some(under) => self.laid_under(under, ROAD_STEP_M.max(tolerance_m)),
                None => self.laid(way, tolerance_m),
            };
            for piece in cut_at_tile_edges(&laid, tile_degrees) {
                let (Some(first), Some(second)) = (piece.first(), piece.get(1)) else {
                    continue;
                };
                let middle = (
                    (first.at.0 + second.at.0) / 2.0,
                    (first.at.1 + second.at.1) / 2.0,
                );
                let Some(tile) = tiles.get_mut(&tile_of(middle)) else {
                    continue;
                };
                let on_the_ground = steps_up == 0
                    && !way.on_pier
                    && under.is_none()
                    && way.width_m > 0.0
                    && !piece.iter().any(|laid| laid.on_bridge);
                let lays = Lays::of(way.kind).filter(|_| on_the_ground);
                let (points, leans) = if let Some(lays) = lays {
                    self.lie_on_the_ground(&piece, way.width_m, lays)
                } else {
                    let points = piece.iter().map(|laid| RoadPoint {
                        point: point(laid.at),
                        height_m: laid.height_m,
                    });
                    (points.collect(), Vec::new())
                };
                let is_street = lays == Some(Lays::Street);
                let crowns = if is_street {
                    self.crowns(way, &points, &leans)
                } else {
                    Vec::new()
                };
                tile.roads.push(Road {
                    columns: None,
                    points,
                    leans,
                    crowns,
                    round: way.round,
                    steps: way.steps,
                    width_m: way.width_m,
                    kind: way.kind,
                    one_way: way.one_way,
                    trains: way.trains,
                    bridges: bridges_of(&piece),
                });
            }
        }

        if steps_up == 0 {
            // Doors are only cut at the finest level, where the outline
            // is the one the door was measured on.
            for front in &self.shopfronts {
                let Some((id, building)) = placed.get(&front.building) else {
                    continue;
                };
                if let Some(tile) = tiles.get_mut(id) {
                    tile.places.push(Place {
                        letting: ow_built::Letting::default(),
                        building: *building,
                        edge: front.edge,
                        along: front.along,
                        floor_m: front.floor_m,
                        kind: front.kind,
                        seed: front.seed,
                    });
                }
            }
            for tree in &self.trees {
                if let Some(tile) = tiles.get_mut(&tile_of((
                    tree.point.longitude_deg,
                    tree.point.latitude_deg,
                ))) {
                    tile.trees.push(*tree);
                }
            }
            let wild: BTreeMap<TileId, usize> = tiles
                .iter()
                .map(|(id, tile)| (*id, tile.trees.len()))
                .collect();
            for tree in &self.street_trees {
                let at = (tree.point.longitude_deg, tree.point.latitude_deg);
                if let Some(tile) = tiles.get_mut(&tile_of(at)) {
                    tile.trees.push(*tree);
                }
            }
            for (id, tile) in &mut tiles {
                let from = wild.get(id).copied().unwrap_or_default();
                // Where doors are goes by the corners as they are kept, which are rounded.
                if let Ok(kept) = BuiltTile::decode(&tile.encode()) {
                    *tile = kept;
                }
                avenues::keep_clear_of_posts(tile, from);
                trunks::keep_ways_free(tile);
                self.lay_yards(tile);
                ow_built::add_sun_roofs(tile);
            }
        }

        // Names: a level carries the names that can be read from the
        // distances it is drawn at.
        let last_rank = match steps_up {
            0 => u8::MAX,
            1 => 4,
            2 => 3,
            _ => 2,
        };
        for label in &self.labels {
            if label.rank > last_rank {
                continue;
            }
            if let Some(tile) = tiles.get_mut(&tile_of((
                label.point.longitude_deg,
                label.point.latitude_deg,
            ))) {
                tile.labels.push(label.clone());
            }
        }
        let mut tiles: Vec<BuiltTile> = tiles.into_values().collect();
        if steps_up == 0 {
            // Which takes all that is round each house.
            for tile in &mut tiles {
                stand_on_stilts(tile);
            }
        }
        tiles
    }

    /// Counts the names, for the summary. Call when everything is added.
    pub fn finish(&mut self) {
        self.summary.labels = self.labels.len();
    }

    /// Records what was written.
    pub fn wrote(&mut self, tiles: usize, bytes: u64) {
        self.summary.tiles += tiles;
        self.summary.bytes += bytes;
    }
}

/// Splits rows of tiles into bands of at most [`BAND_TILES`] tiles, or of
/// one row where a row alone is longer.
fn split_rows(rows: RangeInclusive<u32>, columns: u32) -> Vec<RangeInclusive<u32>> {
    let deep = (BAND_TILES / columns.max(1)).max(1);
    let last = *rows.end();
    rows.step_by(deep as usize)
        .map(|first| first..=last.min(first.saturating_add(deep - 1)))
        .collect()
}

/// Whether any of a road may lie in some rows of tiles. A row to spare on
/// each side allows for rounding where a road runs along a tile's edge.
fn reaches_rows(way: &Way, level: u8, rows: &RangeInclusive<u32>) -> bool {
    let row = |latitude_deg: f64| TileId::containing(level, latitude_deg.to_radians(), 0.0).y;
    let mut least = f64::INFINITY;
    let mut most = f64::NEG_INFINITY;
    for (_, latitude_deg) in &way.points {
        least = least.min(*latitude_deg);
        most = most.max(*latitude_deg);
    }
    if least > most {
        return false;
    }
    let (a, b) = (row(least), row(most));
    a.min(b) <= rows.end().saturating_add(1) && a.max(b).saturating_add(1) >= *rows.start()
}

/// A line with its corners rounded, as whoever walks or rides along it would go.
fn rounded(metric: &Metric, line: &[Position]) -> Vec<Position> {
    let mut points: Vec<Position> = line.first().copied().into_iter().collect();
    for three in line.windows(3) {
        let [before, corner, after] = three else {
            continue;
        };
        let at = metric.metres(*corner);
        let way = |to: Position| {
            let to = metric.metres(to);
            let (dx, dy) = (to.0 - at.0, to.1 - at.1);
            let far_m = dx.hypot(dy).max(SAME_POINT_M);
            ((dx / far_m, dy / far_m), far_m)
        };
        let ((back, back_m), (on, on_m)) = (way(*before), way(*after));
        // Straight on is no turn, and back the way it came is half a circle.
        let turns = (-(back.0 * on.0 + back.1 * on.1)).clamp(-1.0, 1.0).acos();
        let cut_m = PATH_ROUND_M.min(back_m.min(on_m) * PATH_ROUND_SHARE);
        if turns < PATH_TURN_RAD || cut_m < PATH_ROUND_LEAST_M {
            points.push(*corner);
            continue;
        }
        let pieces = (turns / PATH_TURN_RAD).ceil().clamp(2.0, 6.0) as usize;
        points.extend((0..=pieces).map(|piece| {
            // A curve that leaves one side and meets the other along it.
            let share = piece as f64 / pieces as f64;
            let (near, far) = ((1.0 - share).powi(2) * cut_m, share.powi(2) * cut_m);
            metric.position((
                at.0 + back.0 * near + on.0 * far,
                at.1 + back.1 * near + on.1 * far,
            ))
        }));
    }
    points.extend(line.get(1..).and_then(<[Position]>::last));
    points
}

/// Cuts a line wherever it crosses the edge of a tile, so that each piece
/// lies in one tile. Pieces share the point on the edge.
fn cut_at_tile_edges(line: &[LaidPoint], tile_degrees: f64) -> Vec<Vec<LaidPoint>> {
    let cell = |position: Position| {
        (
            ((position.0 + 180.0) / tile_degrees).floor(),
            ((position.1 + 90.0) / tile_degrees).floor(),
        )
    };
    let mut pieces = Vec::new();
    let mut piece: Vec<LaidPoint> = Vec::new();
    for pair in line.windows(2) {
        let [a, b] = pair else { continue };
        if piece.is_empty() {
            piece.push(*a);
        }
        let (from, to) = (cell(a.at), cell(b.at));
        let mut crossings: Vec<f64> = Vec::new();
        let mut edges = |start: f64, end: f64, from: f64, to: f64, offset: f64| {
            let (low, high) = (from.min(to) as i64, from.max(to) as i64);
            for edge in low + 1..=high {
                let at = edge as f64 * tile_degrees - offset;
                if (end - start).abs() > 0.0 {
                    crossings.push((at - start) / (end - start));
                }
            }
        };
        edges(a.at.0, b.at.0, from.0, to.0, 180.0);
        edges(a.at.1, b.at.1, from.1, to.1, 90.0);
        crossings.retain(|t| *t > 0.0 && *t < 1.0);
        crossings.sort_by(f64::total_cmp);
        for t in crossings {
            let at = LaidPoint {
                at: (
                    a.at.0 + (b.at.0 - a.at.0) * t,
                    a.at.1 + (b.at.1 - a.at.1) * t,
                ),
                height_m: a.height_m + (b.height_m - a.height_m) * t as f32,
                on_bridge: a.on_bridge,
            };
            piece.push(at);
            pieces.push(std::mem::replace(&mut piece, vec![at]));
        }
        piece.push(*b);
    }
    if piece.len() >= 2 {
        pieces.push(piece);
    }
    pieces
}

/// The parts of a laid road that are on bridges, by the places of their
/// first and last points.
fn bridges_of(piece: &[LaidPoint]) -> Vec<(u16, u16)> {
    let mut bridges: Vec<(u16, u16)> = Vec::new();
    for (index, laid) in piece.iter().enumerate().take(piece.len().saturating_sub(1)) {
        let Ok(from) = u16::try_from(index) else {
            break;
        };
        match bridges.last_mut() {
            _ if !laid.on_bridge => {}
            Some(last) if last.1 == from => last.1 = from.saturating_add(1),
            _ => bridges.push((from, from.saturating_add(1))),
        }
    }
    bridges
}

/// The numbers of the buildings that are left out, when each list, a tile's, keeps `most` of its
/// buildings at the most: those with the largest first value.
fn too_many(lists: impl Iterator<Item = Vec<(f64, usize)>>, most: usize) -> HashSet<usize> {
    let mut left_out = HashSet::new();
    for mut list in lists.filter(|list| list.len() > most) {
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        left_out.extend(list.iter().skip(most).map(|(_, number)| number));
    }
    left_out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_set_holds_what_is_put_in_and_nothing_off_its_grid() {
        let mut set = CellSet::new(100, 70);
        set.insert(0, 0);
        set.insert(99, 69);
        set.insert(64, 1);
        set.insert(100, 5);
        set.insert(-1, 5);
        set.insert(5, 70);
        assert!(set.contains(0, 0) && set.contains(99, 69) && set.contains(64, 1));
        assert!(!set.contains(1, 0) && !set.contains(63, 1) && !set.contains(65, 1));
        assert!(!set.contains(100, 5) && !set.contains(-1, 5) && !set.contains(5, 70));
        // (100, 5) must not have wrapped round to the start of row 6.
        assert!(!set.contains(0, 6));
    }

    #[test]
    fn bands_cover_every_row_once_and_stay_small() {
        for (rows, columns) in [(5..=5, 1), (10..=999, 256), (0..=7, BAND_TILES * 3)] {
            let bands = split_rows(rows.clone(), columns);
            let covered: Vec<u32> = bands.iter().cloned().flatten().collect();
            assert_eq!(covered, rows.collect::<Vec<_>>());
            for band in bands {
                let deep = band.end() - band.start() + 1;
                assert!(deep == 1 || deep * columns <= BAND_TILES);
            }
        }
    }

    #[test]
    fn a_tile_with_too_many_buildings_keeps_those_that_are_seen_best() {
        let dense = vec![(20.0, 0), (300.0, 1), (15.0, 2), (120.0, 3)];
        let sparse = vec![(1.0, 4), (2.0, 5)];
        let left_out = too_many([dense, sparse].into_iter(), 2);
        assert_eq!(left_out, HashSet::from([0, 2]));
    }

    #[test]
    fn a_road_reaches_the_rows_it_crosses_and_no_far_ones() {
        let way = Way {
            round: None,
            kind: RoadKind::Minor,
            width_m: 6.0,
            points: vec![(-118.5, 34.00), (-118.5, 34.10)],
            name: None,
            on_pier: false,
            trains: ow_built::Trains::None,
            one_way: false,
            bridges: Vec::new(),
            steps: false,
        };
        let level = FINEST_LEVEL;
        let row = |latitude_deg: f64| TileId::containing(level, latitude_deg.to_radians(), 0.0).y;
        let (a, b) = (row(34.00), row(34.10));
        let (first, last) = (a.min(b), a.max(b));
        assert!(last > first + 1);
        for y in first..=last {
            assert!(reaches_rows(&way, level, &(y..=y)));
        }
        assert!(!reaches_rows(&way, level, &(last + 5..=last + 9)));
        assert!(!reaches_rows(&way, level, &(first - 9..=first - 5)));
    }

    #[test]
    fn the_corners_of_a_footpath_are_rounded_and_its_ends_stay() {
        let metric = Metric::at((-118.5, 34.0));
        let line: Vec<Position> = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (21.0, 40.0)]
            .map(|at| metric.position(at))
            .to_vec();
        let round: Vec<(f64, f64)> = rounded(&metric, &line)
            .into_iter()
            .map(|at| metric.metres(at))
            .collect();
        let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1) < 0.01;
        assert!(near(round[0], (0.0, 0.0)) && near(round[round.len() - 1], (21.0, 40.0)));
        assert!(near(round[1], (16.0, 0.0)), "{round:?}");
        // The bend of three degrees stays a corner, and the other one is cut by 1.4 m.
        assert!(round.iter().any(|at| near(*at, (20.0, 20.0))));
        let off = |at: &(f64, f64)| (at.0 - 20.0).hypot(at.1);
        let nearest = round.iter().map(off).fold(f64::MAX, f64::min);
        assert!((nearest - 1.41).abs() < 0.1, "{nearest}");
        for three in round.windows(3) {
            let way = |a: (f64, f64), b: (f64, f64)| (b.1 - a.1).atan2(b.0 - a.0);
            assert!(way(three[1], three[2]) - way(three[0], three[1]) < 0.5);
        }
    }

    #[test]
    fn chances_are_steady_and_spread() {
        assert_eq!(chance(7, 1), chance(7, 1));
        assert_ne!(chance(7, 1), chance(7, 2));
        let mean = (0..1_000).map(|seed| chance(seed, 3)).sum::<f64>() / 1_000.0;
        assert!((mean - 0.5).abs() < 0.05, "{mean}");
    }

    #[test]
    fn simplifying_keeps_corners_and_drops_points_on_straight_sides() {
        let metric = Metric::at((-118.5, 34.0));
        let step = 10.0 / METRES_PER_DEGREE;
        let line = [
            (-118.5, 34.0),
            (-118.5, 34.0 + step),
            (-118.5, 34.0 + 2.0 * step),
            (-118.5 + step, 34.0 + 2.0 * step),
        ];
        let simple = simplify(&metric, &line, 0.4);
        assert_eq!(simple.len(), 3);
        assert_eq!(simple[1], line[2]);
        assert!(
            (area_m2(&metric, &[line[0], line[2], line[3]])
                - 10.0 * 20.0 * 34.0_f64.to_radians().cos() / 2.0)
                .abs()
                < 1.0
        );
    }

    #[test]
    fn inside_tells_a_square_from_its_surroundings() {
        let square = [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)];
        assert!(inside(&square, (1.0, 1.0)));
        assert!(!inside(&square, (3.0, 1.0)));
        assert!(!inside(&square, (1.0, -0.5)));
    }

    #[test]
    fn a_bus_stop_has_a_shelter_only_where_the_source_says_so() {
        let word = |text: &str| Value::Text(text.to_owned());
        let row = |class: &str, notes: &[(&str, &str)]| -> Row {
            let notes = notes.iter().map(|(k, v)| (word(k), word(v))).collect();
            vec![
                ("class".to_owned(), word(class)),
                ("source_tags".to_owned(), Value::Map(notes)),
            ]
        };
        let sheltered = [("bus", "yes"), ("shelter", "yes")];
        let kind = |class, notes: &[(&str, &str)]| standing_kind(&row(class, notes));
        assert_eq!(kind("bus_stop", &sheltered), Some(FittingKind::BusShelter));
        assert_eq!(
            kind("bus_stop", &[("shelter", "no")]),
            Some(FittingKind::BusStop)
        );
        assert_eq!(kind("bus_stop", &[]), Some(FittingKind::BusStop));
        assert_eq!(kind("bench", &[]), Some(FittingKind::Bench));
        assert_eq!(kind("pier", &sheltered), None);
    }

    #[test]
    fn colours_read_from_hex_and_nothing_else() {
        assert_eq!(hex_color("#ff8000"), Some([255, 128, 0]));
        assert_eq!(as_painted([0, 128, 0]), [58, 128, 58]);
        assert_eq!(as_painted([200, 180, 150]), [200, 180, 150]);
        assert_eq!(as_painted([0; 3]), [0; 3]);
        assert_eq!(hex_color("ff8000"), None);
        assert_eq!(hex_color("#ff80"), None);
        assert_eq!(hex_color("#gg8000"), None);
    }

    #[test]
    fn a_line_is_cut_where_it_leaves_a_tile_and_heights_are_carried_across() {
        // Tiles one degree wide: the line crosses x = -118 and y = 35.
        let laid = |at: Position, height_m: f32, on_bridge: bool| LaidPoint {
            at,
            height_m,
            on_bridge,
        };
        let line = [
            laid((-118.5, 34.5), 10.0, false),
            laid((-117.5, 34.5), 20.0, true),
            laid((-117.5, 35.5), 40.0, false),
        ];
        let pieces = cut_at_tile_edges(&line, 1.0);
        assert_eq!(pieces.len(), 3);
        assert_eq!(pieces[0].last().unwrap().at, (-118.0, 34.5));
        assert!((pieces[0].last().unwrap().height_m - 15.0).abs() < 1e-4);
        assert_eq!(pieces[1].first(), pieces[0].last());
        assert_eq!(pieces[2].first().unwrap().at, (-117.5, 35.0));
        assert!((pieces[2].first().unwrap().height_m - 30.0).abs() < 1e-4);
        // The bridge begins in the middle piece and goes on in the last.
        assert_eq!(bridges_of(&pieces[0]), []);
        assert_eq!(bridges_of(&pieces[1]), [(1, 2)]);
        assert_eq!(bridges_of(&pieces[2]), [(0, 1)]);
        // A line inside one tile stays whole.
        assert_eq!(cut_at_tile_edges(&line[..1], 1.0).len(), 0);
        let short = [line[1], laid((-117.4, 34.6), 0.0, false)];
        assert_eq!(cut_at_tile_edges(&short, 1.0).len(), 1);
    }

    /// Ground 30 m high with a cutting 10 m deep along the meridian of
    /// 118.5 degrees west: its floor is 30 m wide and each side 20 m.
    pub(super) struct Cutting;

    impl Heights for Cutting {
        fn sample(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
            let away_m =
                (longitude_deg + 118.5).abs() * METRES_PER_DEGREE * latitude_deg.to_radians().cos();
            Some(20.0 + ((away_m - 15.0) / 2.0).clamp(0.0, 10.0) as f32)
        }
    }

    /// Ground that climbs a tenth of a metre a metre to the north.
    struct Slope;

    impl Heights for Slope {
        fn sample(&self, latitude_deg: f64, _: f64) -> Option<f32> {
            Some((20.0 + (latitude_deg - 34.05) * METRES_PER_DEGREE * 0.1) as f32)
        }
    }

    #[test]
    fn a_footpath_lies_on_a_slope_and_follows_a_hump() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let laid = |at: Position| LaidPoint {
            at,
            height_m: 0.0,
            on_bridge: false,
        };
        // East along a slope up to the north, which is to its left.
        let city = City::new(bounds, &Slope, &scene);
        let short = [laid((-118.4990, 34.05)), laid((-118.4989, 34.05))];
        let (points, leans) = city.lie_on_the_ground(&short, 2.0, Lays::Path);
        assert_eq!(points.len(), 2);
        assert!(
            leans.iter().all(|lean| (lean - 0.1).abs() < 0.01),
            "{leans:?}"
        );
        // So does a street, and no ground comes through what is drawn 8 cm over it.
        let (points, leans) = city.lie_on_the_ground(&short, 8.0, Lays::Street);
        assert!(
            leans.iter().all(|lean| (lean - 0.1).abs() < 0.01),
            "{leans:?}"
        );
        let middle_m = city.ground_m((-118.4990, 34.05));
        let over_m = points[0].height_m + 0.08 - middle_m;
        assert!((0.02..=0.09).contains(&over_m), "{over_m}");
        // Down into a cutting whose side is ten metres high and on over its floor.
        let city = City::new(bounds, &Cutting, &scene);
        let down = [laid((-118.5005, 34.05)), laid((-118.5000, 34.05))];
        let (points, _) = city.lie_on_the_ground(&down, 2.0, Lays::Path);
        assert!(points.len() > 3, "{points:?}");
        for point in &points {
            let place = (point.point.longitude_deg, point.point.latitude_deg);
            assert!((point.height_m - city.ground_m(place)).abs() < 0.05);
        }
    }

    #[test]
    fn the_floor_of_a_shop_lies_over_the_ground_of_its_room() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let city = City::new(bounds, &Slope, &scene);
        let corner = |east_m: f64, north_m: f64| {
            let across = METRES_PER_DEGREE * 34.05_f64.to_radians().cos();
            GeoPoint::new(
                -118.5 + east_m / across,
                34.05 + north_m / METRES_PER_DEGREE,
            )
        };
        let floor_m = |deep_m: f64, height_m: f32, runs_back: bool| {
            let mut footprint = vec![
                corner(0.0, 0.0),
                corner(20.0, 0.0),
                corner(20.0, deep_m),
                corner(0.0, deep_m),
            ];
            let mut wall = (footprint[0], footprint[1]);
            if runs_back {
                footprint.reverse();
                wall = (wall.1, wall.0);
            }
            let shop = Building {
                footprint,
                base_m: 20.0,
                height_m,
                roof: Roof::Flat,
                roof_height_m: 0.0,
                wall_color: [200; 3],
                roof_color: [90; 3],
                purpose: ow_built::Purpose::Other,
                style: ow_built::Style::Plain,
                ground_m: Vec::new(),
                courts: Vec::new(),
                stilts: None,
            };
            let door = corner(10.0, 0.0);
            city.shop_floor_m(&shop, wall, (door.longitude_deg, door.latitude_deg))
        };
        // Over the ground 8 m in, whichever way round its corners run, and
        // no higher for a deeper building.
        for deep_m in [8.5, 60.0] {
            for runs_back in [false, true] {
                let floor_m = floor_m(deep_m, 8.0, runs_back);
                assert!((20.6..20.9).contains(&floor_m), "{floor_m}");
            }
        }
        // A low one keeps its doorway under its roof.
        assert!((floor_m(60.0, 2.6, false) - 20.0).abs() < 0.01);
    }

    /// A segment of road along a line.
    pub(super) fn segment_at(line: &[Position]) -> Row {
        let mut wkb = vec![1, 2, 0, 0, 0];
        wkb.extend((line.len() as u32).to_le_bytes());
        for (longitude, latitude) in line {
            wkb.extend(longitude.to_le_bytes());
            wkb.extend(latitude.to_le_bytes());
        }
        vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            ("subtype".to_owned(), Value::Text("road".to_owned())),
            ("class".to_owned(), Value::Text("secondary".to_owned())),
        ]
    }

    /// A segment of road between two places, given in metres east of the
    /// cutting's middle, with what else the source says of it.
    fn segment(east_m: (f64, f64), more: &[(&str, Value)]) -> Row {
        let line = [east_m.0, east_m.1].map(|east_m| {
            let degree_m = METRES_PER_DEGREE * 34.05_f64.to_radians().cos();
            (-118.5 + east_m / degree_m, 34.05)
        });
        let mut row = segment_at(&line);
        row.extend(
            more.iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone())),
        );
        row
    }

    fn on_bridge(from: f64, to: f64) -> (&'static str, Value) {
        let flag = Value::List(vec![Value::Text("is_bridge".to_owned())]);
        let between = Value::List(vec![Value::Float(from), Value::Float(to)]);
        let rule = vec![("values".to_owned(), flag), ("between".to_owned(), between)];
        ("road_flags", Value::List(vec![Value::Record(rule)]))
    }

    /// The roads of the source's rows, laid over the cutting.
    fn laid_over_cutting(rows: &[Row]) -> Vec<Vec<LaidPoint>> {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_segments(rows);
        city.ways.iter().map(|way| city.laid(way, 0.0)).collect()
    }

    #[test]
    fn a_bridge_runs_level_from_one_lip_of_a_cutting_to_the_other() {
        // The map has it end 5 m short of each lip.
        let roads = laid_over_cutting(&[segment((-100.0, 100.0), &[on_bridge(0.35, 0.65)])]);
        let deck: Vec<&LaidPoint> = roads[0].iter().filter(|point| point.on_bridge).collect();
        assert!(deck.len() >= 5);
        assert!(deck.iter().all(|point| point.height_m > 29.0), "{deck:?}");
        // The road under it stays on the floor.
        let under = laid_over_cutting(&[segment((-100.0, 100.0), &[])]);
        let lowest = under[0]
            .iter()
            .map(|point| point.height_m)
            .fold(f32::MAX, f32::min);
        assert!((lowest - 20.0).abs() < 0.5, "{lowest}");
    }

    #[test]
    fn a_boardwalk_lies_on_the_ground_and_a_footbridge_does_not() {
        let deck_of = |east_m: (f64, f64)| {
            let mut row = segment(east_m, &[on_bridge(0.0, 1.0)]);
            for (name, value) in &mut row {
                if name == "class" {
                    *value = Value::Text("footway".to_owned());
                }
            }
            let laid = laid_over_cutting(&[row]);
            laid[0].iter().filter(|point| point.on_bridge).count()
        };
        // Beside the cutting, and over it.
        assert_eq!(deck_of((100.0, 200.0)), 0);
        assert!(deck_of((-60.0, 60.0)) > 0);
        // A short one may cross a ditch nobody has measured.
        assert!(deck_of((100.0, 120.0)) > 0);
    }

    #[test]
    fn a_railway_crosses_on_the_bridge_that_is_drawn_along_it() {
        let track = |east_m: (f64, f64)| {
            let mut row = segment(east_m, &[]);
            row[1].1 = Value::Text("rail".to_owned());
            row[2].1 = Value::Null;
            row
        };
        let mut bridge = segment((-30.0, 30.0), &[]);
        bridge[2].1 = Value::Text("bridge".to_owned());
        let tag = |kind: &str| {
            let tags = vec![(Value::Text(kind.to_owned()), Value::Text("yes".to_owned()))];
            ("source_tags".to_owned(), Value::Map(tags))
        };
        let lowest = |kind: &str| {
            let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
            let scene = Mosaic::new(Vec::new());
            let mut city = City::new(bounds, &Cutting, &scene);
            let mut bridge = bridge.clone();
            bridge.push(tag(kind));
            city.add_infrastructure(&[bridge]);
            city.add_segments(&[track((-100.0, 100.0))]);
            city.laid(&city.ways[0], 0.0)
                .iter()
                .map(|point| point.height_m)
                .fold(f32::MAX, f32::min)
        };
        assert!(lowest("railway") > 29.0, "{}", lowest("railway"));
        // A road's bridge says nothing of the track.
        assert!(lowest("highway") < 21.0, "{}", lowest("highway"));
    }

    /// A track across the cutting, in pieces, with a bridge on it 460 to 540
    /// metres along, and roads across it at places along it.
    fn railway(pieces: &[(f64, f64)], roads_m: &[f64]) -> Way {
        let mut rows: Vec<Row> = pieces
            .iter()
            .map(|piece| {
                let mut track = segment(*piece, &[]);
                track[1].1 = Value::Text("rail".to_owned());
                track[2].1 = Value::Null;
                track
            })
            .collect();
        let mut bridge = segment((460.0, 540.0), &[]);
        bridge[2].1 = Value::Text("bridge".to_owned());
        let tags = vec![(
            Value::Text("railway".to_owned()),
            Value::Text("light_rail".to_owned()),
        )];
        bridge.push(("source_tags".to_owned(), Value::Map(tags)));
        for along_m in roads_m {
            let mut road = segment((*along_m, *along_m), &[]);
            let longitude = -118.5 + along_m / (METRES_PER_DEGREE * 34.05_f64.to_radians().cos());
            let mut wkb = vec![1, 2, 0, 0, 0, 2, 0, 0, 0];
            for latitude in [34.049_f64, 34.051] {
                wkb.extend(longitude.to_le_bytes());
                wkb.extend(latitude.to_le_bytes());
            }
            road[0].1 = Value::Bytes(wkb);
            rows.push(road);
        }
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_infrastructure(&[bridge]);
        city.add_segments(&rows);
        assert_eq!(city.ways.len(), 1 + roads_m.len());
        city.ways[0].clone()
    }

    /// Where each deck of a track is, in metres along it from the first
    /// point, and how high.
    fn decks(way: &Way) -> Vec<[f64; 4]> {
        let along = |index: usize| {
            (way.points[index].0 - way.points[0].0)
                * METRES_PER_DEGREE
                * 34.05_f64.to_radians().cos()
        };
        way.bridges
            .iter()
            .map(|span| {
                [
                    along(span.first),
                    f64::from(span.from_m),
                    along(span.last),
                    f64::from(span.to_m),
                ]
            })
            .collect()
    }

    fn assert_decks(way: &Way, wanted: &[[f64; 4]]) {
        let found = decks(way);
        let near = |a: &[f64; 4], b: &[f64; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0);
        assert!(
            found.len() == wanted.len() && found.iter().zip(wanted).all(|(a, b)| near(a, b)),
            "{found:?} is not {wanted:?}"
        );
    }

    #[test]
    fn a_railway_bridge_on_level_ground_climbs_over_the_road() {
        // Ground at 30 m, east of the cutting. Each ramp is as long as its
        // slope asks for. The track is in two pieces, and the bridge ends
        // where they meet.
        let (deck_m, ramp_m) = (30.0 + RAIL_OVER_ROAD_M, RAIL_OVER_ROAD_M / RAIL_RAMP_SLOPE);
        let wanted = [
            [360.0 - ramp_m, 30.0, 360.0, deck_m],
            [360.0, deck_m, 440.0, deck_m],
            [440.0, deck_m, 440.0 + ramp_m, 30.0],
        ];
        assert_decks(&railway(&[(100.0, 900.0)], &[500.0]), &wanted);
        assert_decks(
            &railway(&[(100.0, 540.0), (540.0, 900.0)], &[500.0]),
            &wanted,
        );
    }

    #[test]
    fn a_railway_bridge_goes_on_over_a_road_too_near_its_end() {
        let way = railway(&[(100.0, 900.0)], &[500.0, 560.0]);
        let found = decks(&way);
        // The deck is level to the far side of the second road.
        assert!((460.0..470.0).contains(&found[1][2]), "{found:?}");
        assert!((found[1][1] - found[1][3]).abs() < 0.1, "{found:?}");
        assert_eq!(found.len(), 3);
    }

    #[test]
    fn the_tracks_of_one_structure_are_as_high_as_each_other() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let city = City::new(bounds, &Cutting, &scene);
        // Two tracks 5 m apart on ramps of 300 m, one of which has its top 100 m further
        // on than the other.
        let track = |north_m: f64, top_m: f64| {
            let points = [0.0, top_m, 700.0].map(|east_m| city.metric.position((east_m, north_m)));
            let span = |first: usize, from_m: f32, to_m: f32| Span {
                first,
                last: first + 1,
                from_m,
                to_m,
                level: 1,
            };
            Way {
                round: None,
                kind: RoadKind::Rail,
                width_m: 3.0,
                points: points.to_vec(),
                name: None,
                on_pier: false,
                trains: ow_built::Trains::None,
                one_way: true,
                bridges: vec![span(0, 30.0, 38.0), span(1, 38.0, 30.0)],
                steps: false,
            }
        };
        let (near, far) = (track(0.0, 300.0), track(5.0, 400.0));
        let level = |way: &Way, other: &Way| city.levelled(way.clone(), &city.rail_decks(other));
        let (level_near, level_far) = (level(&near, &far), level(&far, &near));
        let height_at = |way: &Way, east_m: f64| {
            let decks = city.rail_decks(way);
            let heights = decks
                .iter()
                .filter_map(|deck| deck.height_beside_m((east_m, 0.0), (1.0, 0.0)));
            heights.reduce(f64::max).unwrap()
        };
        assert!((height_at(&near, 400.0) - height_at(&far, 400.0)).abs() > 1.5);
        for step in 5..65 {
            let east_m = f64::from(step) * 10.0;
            let (a, b) = (
                height_at(&level_near, east_m),
                height_at(&level_far, east_m),
            );
            assert!((a - b).abs() < 0.2, "{a} and {b} at {east_m} m");
        }
        // The feet of the ramps stay on the ground, and one alone is as it was.
        for foot in [level_near.bridges[0].from_m, level_far.bridges[0].from_m] {
            assert!((foot - 30.0).abs() < 0.01, "{foot}");
        }
        assert_eq!(city.levelled(near.clone(), &[]).bridges.len(), 2);
    }

    #[test]
    fn a_bridge_in_two_segments_does_not_come_down_where_they_meet() {
        let roads = laid_over_cutting(&[
            segment((-100.0, 0.0), &[on_bridge(0.6, 1.0)]),
            segment((0.0, 100.0), &[on_bridge(0.0, 0.4)]),
        ]);
        let (end, start) = (roads[0].last().unwrap(), roads[1].first().unwrap());
        assert_eq!(end.height_m, start.height_m);
        assert!(end.height_m > 29.0, "{end:?}");
    }

    #[test]
    fn a_road_closed_one_way_runs_the_other_and_is_narrower() {
        let closed_to = |heading: &str| {
            let when = vec![
                ("during".to_owned(), Value::Null),
                ("heading".to_owned(), Value::Text(heading.to_owned())),
                ("mode".to_owned(), Value::Null),
            ];
            let rule = vec![
                ("access_type".to_owned(), Value::Text("denied".to_owned())),
                ("when".to_owned(), Value::Record(when)),
                ("between".to_owned(), Value::Null),
            ];
            (
                "access_restrictions",
                Value::List(vec![Value::Record(rule)]),
            )
        };
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_segments(&[
            segment((-100.0, 100.0), &[]),
            segment((-100.0, 100.0), &[closed_to("backward")]),
            segment((-100.0, 100.0), &[closed_to("forward")]),
        ]);
        let [both, east, west] = city.ways.as_slice() else {
            panic!("three roads");
        };
        assert!(!both.one_way && east.one_way && west.one_way);
        assert!(east.width_m < both.width_m);
        assert_eq!(east.points, both.points);
        assert_eq!(west.points.first(), both.points.last());
    }

    #[test]
    fn tunnels_are_found_wherever_the_flag_is_nested() {
        let flags = Value::List(vec![Value::Record(vec![
            (
                "values".to_owned(),
                Value::List(vec![Value::Text("is_tunnel".to_owned())]),
            ),
            ("between".to_owned(), Value::Null),
        ])]);
        assert!(mentions(&flags, "is_tunnel"));
        assert!(!mentions(&flags, "is_bridge"));
    }

    #[test]
    fn a_pier_the_map_has_twice_is_one() {
        let square = |from: f64, to: f64| vec![(from, from), (to, from), (to, to), (from, to)];
        let pier = square(0.0, 10.0);
        assert!(lies_in(&square(1.0, 6.0), &pier));
        assert!(lies_in(&pier, &pier));
        assert!(!lies_in(&pier, &square(1.0, 6.0)));
        assert!(!lies_in(&square(8.0, 14.0), &pier));
    }
}
