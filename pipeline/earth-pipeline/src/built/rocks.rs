//! Caves, arches of rock, and rocks that lean over, where a place and the heights of the
//! ground allow one.
//!
//! The map has the names of a few and no shapes, and heights every ten metres show none of
//! them. So the region file says where some are, and how often there is one beside the trails
//! of the hills. Where exactly each goes, and which way it runs, is read from the ground: a
//! cave runs into a slope that is steep enough to cover it.

use super::{City, METRES_PER_DEGREE, Metric};
use crate::region::RockSpec;
use crate::sources::overture::{Box2, Row, row_box};
use crate::sources::usgs::Heights;
use crate::wkb::Position;
use ow_built::RoadKind;
use ow_geo::TileId;
use ow_math::SeededRng;
use ow_terrain::{Cave, CaveSection, Crag, Stone};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The coarsest tiles that hold them: from further away they are too small to be seen.
const COARSEST_LEVEL: u8 = 14;
/// The finest tiles there are. Each lies in one of them.
const FINEST_LEVEL: u8 = crate::plan::FINEST_LEVEL;
/// How far apart the sections of a cave are, in metres.
const SECTION_M: f64 = 1.2;
/// How far from the edge of its tile each stays, in metres.
const FROM_EDGE_M: f64 = 6.0;
/// How far round the place that the region file gives a place for a cave is looked for, and
/// how far apart the places tried are, in metres.
const LOOKS_M: f64 = 70.0;
const LOOKS_EVERY_M: f64 = 5.0;
/// How far from a slope's foot the hill has to cover a cave, in metres.
const COVERED_BY_M: f64 = 10.0;
/// How far before a cave the ground is looked at, in metres, and how steep it may be there, in
/// metres up for each metre along, for somebody to walk up to it.
const BEFORE_M: f64 = 8.0;
const BEFORE_SLOPE: f64 = 0.7;
/// How much the ground may rise across a cave, in metres for each metre.
const ACROSS: f64 = 0.35;
/// How much a floor rises inwards, in metres for each metre, so that no rain stands on it.
const RISES: f64 = 0.02;
/// How steep the ground is measured over, in metres.
const SPAN_M: f64 = 8.0;
/// The steepest ground a crag stands on, in metres up for each metre along.
const CRAG_SLOPE: f64 = 0.5;
/// How far from the middle of a trail one beside it is, at the least and at the most.
const FROM_TRAIL_M: (f64, f64) = (9.0, 42.0);
/// How far from any other road, and from a building, one is at the least, in metres.
const FROM_ROAD_M: f64 = 30.0;
const FROM_BUILDING_M: f64 = 30.0;
/// The lowest ground that one beside a trail is on, in metres, for the shore is no place for
/// the rock of the hills.
const LOWEST_M: f32 = 25.0;

/// The height that the walls of a cave of the shore stand on, in metres: under the floor of the
/// sea where one begins. The sources say only where the sea is, and not how deep.
const SEA_FOOT_M: f64 = -2.4;

/// The heights of the shore that tide pools lie at, in metres above the ellipsoid: where the
/// high tide goes over them and the low one leaves them. The sea is at 0.79 between the two.
const POOLS_AT_M: (f64, f64) = (0.45, 1.75);
/// The steepest shore they lie on, in metres up for each metre along, how far apart they are at
/// the least, in metres, and how many places are tried for each.
const POOL_SLOPE: f64 = 0.16;
const POOLS_APART_M: f64 = 4.4;
const POOL_TRIES: usize = 60;
/// How far they reach along and how high they are, from and to, in metres, how much wide they
/// are for that length, and how far their edge is under the top, in metres.
const POOL_LONG_M: (f64, f64) = (1.6, 2.9);
const POOL_HIGH_M: (f64, f64) = (0.8, 1.05);
const POOL_WIDE: (f64, f64) = (0.7, 0.95);
const POOL_EDGE_UNDER_M: f64 = 0.28;
/// How much further than their top their foot reaches, from and to, as a share of it: such rocks
/// slope down into the sand and into each other, and do not stand on it like pots.
const POOL_FOOT: (f64, f64) = (1.35, 1.75);

/// How a cave is to be.
#[derive(Debug, Clone, Copy)]
struct Wanted {
    /// How far its walls are from the middle at the mouth, in metres.
    half_m: f64,
    /// How high it is there, in metres.
    high_m: f64,
    /// How far it goes in, in metres.
    deep_m: f64,
    /// How high its floor is over the ground before it, in metres.
    sill_m: f64,
    /// How far the top of the mouth leans out, in metres.
    leans_m: f64,
    /// How thick the rock over the mouth is, in metres.
    thick_m: f64,
    seed: u32,
}

/// A cave with the places of its sections in degrees.
#[derive(Debug, Clone)]
struct Dug {
    places: Vec<Position>,
    cave: Cave,
}

/// The caves and crags of a region.
#[derive(Debug, Clone, Default)]
pub struct Rocks {
    caves: Vec<Dug>,
    crags: Vec<(Position, Crag)>,
}

/// The way from a compass heading, as a step east and north.
fn step_of(heading_rad: f64) -> (f64, f64) {
    (heading_rad.sin(), heading_rad.cos())
}

/// The ground about a place, measured in metres from there.
struct Site<'a> {
    ground: &'a dyn Heights,
    metric: Metric,
    middle: Position,
}

impl<'a> Site<'a> {
    fn new(ground: &'a dyn Heights, middle: Position) -> Self {
        Self {
            ground,
            metric: Metric::at(middle),
            middle,
        }
    }

    fn position(&self, (east_m, north_m): (f64, f64)) -> Position {
        (
            self.middle.0 + east_m / self.metric.east_m_per_degree,
            self.middle.1 + north_m / METRES_PER_DEGREE,
        )
    }

    fn ground_m(&self, at_m: (f64, f64)) -> Option<f64> {
        let at = self.position(at_m);
        self.ground.sample(at.1, at.0).map(f64::from)
    }

    /// How steep the ground is at a place, in metres up for each metre along, and which way
    /// it rises, in radians clockwise from north.
    fn rises(&self, at: (f64, f64)) -> Option<(f64, f64)> {
        let half_m = SPAN_M * 0.5;
        let east = self.ground_m((at.0 + half_m, at.1))? - self.ground_m((at.0 - half_m, at.1))?;
        let north = self.ground_m((at.0, at.1 + half_m))? - self.ground_m((at.0, at.1 - half_m))?;
        Some((east.hypot(north) / SPAN_M, east.atan2(north)))
    }
}

/// Digs a cave into the slope at a place, if it covers one there.
fn dig(site: &Site<'_>, mouth: (f64, f64), wanted: &Wanted) -> Option<Dug> {
    let (_, mut heading_rad) = site.rises(mouth)?;
    let out = step_of(heading_rad);
    let before = (mouth.0 - out.0 * BEFORE_M, mouth.1 - out.1 * BEFORE_M);
    let climbs_m = site.ground_m(mouth)? - site.ground_m(before)?;
    if climbs_m.abs() > BEFORE_M * BEFORE_SLOPE {
        return None;
    }
    let mut draws = SeededRng::new(u64::from(wanted.seed));
    let floor_m = site.ground_m(mouth)? + wanted.sill_m + 0.03;
    let turns = draws.range(-0.045, 0.045);
    let is_a_way = wanted.deep_m > wanted.half_m * 2.5;
    let covers_m = wanted.thick_m * 1.5 + 0.3;
    let (mut at, mut along_m) = (mouth, 0.0);
    let (mut places, mut sections) = (Vec::new(), Vec::new());
    let mut is_covered = false;
    while along_m <= wanted.deep_m {
        let share = along_m / wanted.deep_m;
        let left = step_of(heading_rad - FRAC_PI_2);
        // It widens and narrows a little on the way in, and ends lower.
        let swells = if is_a_way {
            1.0 + 0.22 * (along_m * 0.55 + f64::from(wanted.seed % 7)).sin()
        } else {
            1.0 - 0.35 * share * share
        };
        let half_m = wanted.half_m * swells;
        let high_m = wanted.high_m * (1.0 - 0.18 * share);
        let floor_m = floor_m + along_m * RISES;
        let ground =
            |aside_m: f64| site.ground_m((at.0 + left.0 * aside_m, at.1 + left.1 * aside_m));
        let over_m = [ground(-half_m)?, ground(0.0)?, ground(half_m)?];
        let least_m = over_m.into_iter().fold(f64::INFINITY, f64::min) - floor_m;
        if (over_m[0] - over_m[2]).abs() > 2.0 * half_m * ACROSS {
            return None;
        }
        let is_deep = least_m > high_m + covers_m;
        if is_covered && !is_deep {
            // It would come out again.
            return None;
        }
        is_covered = is_deep;
        if !is_covered && along_m > COVERED_BY_M {
            return None;
        }
        places.push(site.position(at));
        sections.push(CaveSection {
            at: [0.0; 2],
            half_m,
            floor_m,
            high_m,
            thick_m: if is_covered { 0.0 } else { wanted.thick_m },
        });
        // One that is only a shelter goes in no further than it has to.
        let ahead = step_of(heading_rad);
        at = (at.0 + ahead.0 * SECTION_M, at.1 + ahead.1 * SECTION_M);
        along_m += SECTION_M;
        if is_a_way && is_covered {
            heading_rad += turns;
        }
    }
    let last = sections.last()?;
    let end_m = site.ground_m(at)? - last.floor_m;
    (sections.len() > 1 && end_m > last.high_m * 0.9).then_some(Dug {
        places,
        cave: Cave {
            stone: Stone::Sandstone,
            seed: wanted.seed,
            has_floor: true,
            is_shut: true,
            leans_m: wanted.leans_m,
            sections,
        },
    })
}

/// Digs a cave where the slope is steepest near a place.
fn dig_near(ground: &dyn Heights, place: Position, wanted: &Wanted) -> Option<Dug> {
    let site = Site::new(ground, place);
    let steps = (LOOKS_M / LOOKS_EVERY_M) as i32;
    let mut best: Option<(f64, Dug)> = None;
    for row in -steps..=steps {
        for column in -steps..=steps {
            let at = (
                f64::from(column) * LOOKS_EVERY_M,
                f64::from(row) * LOOKS_EVERY_M,
            );
            let Some((steep, _)) = site.rises(at) else {
                continue;
            };
            // Nearer is better, but steeper is more so.
            let worth = steep - at.0.hypot(at.1) / LOOKS_M * 0.3;
            if best.as_ref().is_some_and(|(most, _)| worth <= *most) {
                continue;
            }
            if let Some(dug) = dig(&site, at, wanted).filter(|dug| is_in_one_tile(&dug.places, 6.0))
            {
                best = Some((worth, dug));
            }
        }
    }
    best.map(|(_, dug)| dug)
}

/// Stands a crag at a place, with its lean to the side the ground falls to.
fn stand(
    ground: &dyn Heights,
    place: Position,
    (half_m, high_m, edge_m): ([f64; 2], f64, f64),
    (stone, seed): (Stone, u32),
) -> Option<(Position, Crag)> {
    let site = Site::new(ground, place);
    let (steep, up_rad) = site.rises((0.0, 0.0))?;
    if steep > CRAG_SLOPE || !is_in_one_tile(&[place], half_m[0].max(half_m[1])) {
        return None;
    }
    let mut draws = SeededRng::new(u64::from(seed) ^ 0xC4A6);
    Some((
        place,
        Crag {
            stone,
            seed,
            at: [0.0; 2],
            base_m: site.ground_m((0.0, 0.0))?,
            // The slope rises to the left of it.
            heading_rad: (up_rad + FRAC_PI_2).rem_euclid(TAU),
            half_m,
            high_m,
            edge_m,
            foot: draws.range(0.58, 0.7),
            foot_aside: draws.range(0.24, 0.32),
        },
    ))
}

/// Lays low rocks with tide pools on the shore round a place, as many of them as there is room
/// for between the tides.
fn lay_pools(
    ground: &dyn Heights,
    place: Position,
    (count, reach_m): (usize, f64),
    seed: u32,
) -> Vec<(Position, Crag)> {
    let site = Site::new(ground, place);
    let mut draws = SeededRng::new(u64::from(seed) ^ 0x7001);
    let mut laid: Vec<((f64, f64), Crag)> = Vec::new();
    for _ in 0..count * POOL_TRIES {
        if laid.len() >= count {
            break;
        }
        let way = step_of(draws.range(0.0, TAU));
        let away_m = reach_m * draws.next_f64().sqrt();
        let at = (way.0 * away_m, way.1 * away_m);
        let long_m = draws.range(POOL_LONG_M.0, POOL_LONG_M.1);
        let high_m = draws.range(POOL_HIGH_M.0, POOL_HIGH_M.1);
        let crag = Crag {
            stone: Stone::TidePool,
            seed: draws.next_u64() as u32 >> 8,
            at: [0.0; 2],
            base_m: 0.0,
            heading_rad: draws.range(0.0, TAU),
            half_m: [long_m, long_m * draws.range(POOL_WIDE.0, POOL_WIDE.1)],
            high_m,
            edge_m: high_m - POOL_EDGE_UNDER_M,
            foot: draws.range(POOL_FOOT.0, POOL_FOOT.1),
            foot_aside: 0.0,
        };
        let (Some(base_m), Some((steep, _))) = (site.ground_m(at), site.rises(at)) else {
            continue;
        };
        let is_apart =
            (laid.iter()).all(|(other, _)| (other.0 - at.0).hypot(other.1 - at.1) > POOLS_APART_M);
        if (POOLS_AT_M.0..POOLS_AT_M.1).contains(&base_m)
            && steep < POOL_SLOPE
            && is_apart
            && is_in_one_tile(&[site.position(at)], long_m * crag.foot)
        {
            laid.push((at, Crag { base_m, ..crag }));
        }
    }
    let laid = laid.into_iter();
    laid.map(|(at, crag)| (site.position(at), crag)).collect()
}

/// Makes an arch or a cave of the shore, whose floor is that of the sea: so far from the middle
/// to its walls, so high over the sea and so long, in metres.
fn rise_from_the_sea(
    ground: &dyn Heights,
    place: Position,
    heading_rad: f64,
    [half_m, high_m, deep_m]: [f64; 3],
    (is_shut, seed): (bool, u32),
) -> Option<Dug> {
    let site = Site::new(ground, place);
    let ahead = step_of(heading_rad);
    let steps = (deep_m / SECTION_M).ceil().max(2.0) as usize;
    let at = |step: usize| {
        let along_m = deep_m * step as f64 / steps as f64;
        (ahead.0 * along_m, ahead.1 * along_m)
    };
    let sections = (0..=steps).map(|step| {
        let share = step as f64 / steps as f64;
        let swells = 1.0 + 0.2 * (share * 7.0 + f64::from(seed % 5)).sin();
        CaveSection {
            at: [0.0; 2],
            half_m: half_m * swells,
            floor_m: SEA_FOOT_M,
            high_m: high_m * (1.0 - 0.15 * share) - SEA_FOOT_M,
            // Thickest in the middle, as a rock is.
            thick_m: 1.6 + 2.0 * (share * std::f64::consts::PI).sin(),
        }
    });
    let dug = Dug {
        places: (0..=steps).map(|step| site.position(at(step))).collect(),
        cave: Cave {
            stone: Stone::Shore,
            seed,
            has_floor: false,
            is_shut,
            leans_m: 0.8,
            sections: sections.collect(),
        },
    };
    is_in_one_tile(&dug.places, 8.0).then_some(dug)
}

/// Whether places lie in one of the finest tiles, so far from its edge in metres and a little.
fn is_in_one_tile(places: &[Position], reach_m: f64) -> bool {
    let Some(first) = places.first() else {
        return false;
    };
    let tile =
        |at: Position| TileId::containing(FINEST_LEVEL, at.1.to_radians(), at.0.to_radians());
    let within = reach_m + FROM_EDGE_M;
    places.iter().all(|at| {
        let metric = Metric::at(*at);
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .iter()
            .all(|(east, north)| {
                let corner = (
                    at.0 + east * within / metric.east_m_per_degree,
                    at.1 + north * within / METRES_PER_DEGREE,
                );
                tile(corner) == tile(*first)
            })
    })
}

/// How far a place is from the line between two others, in metres.
fn from_line_m(metric: &Metric, at: Position, a: Position, b: Position) -> f64 {
    let flat = |place: Position| {
        (
            (place.0 - at.0) * metric.east_m_per_degree,
            (place.1 - at.1) * METRES_PER_DEGREE,
        )
    };
    let (a, b) = (flat(a), flat(b));
    let way = (b.0 - a.0, b.1 - a.1);
    let long2 = (way.0 * way.0 + way.1 * way.1).max(1e-9);
    let share = (-(a.0 * way.0 + a.1 * way.1) / long2).clamp(0.0, 1.0);
    (a.0 + way.0 * share).hypot(a.1 + way.1 * share)
}

impl Rocks {
    /// How many caves and arches there are, and how many crags.
    pub fn count(&self) -> (usize, usize) {
        (self.caves.len(), self.crags.len())
    }

    /// Where each is, for the log: what it is, and its latitude, longitude and the heading its
    /// mouth is gone into by, in degrees.
    pub fn list(&self) -> Vec<String> {
        let caves = self.caves.iter().filter_map(|dug| {
            let [first, second, ..] = &dug.places[..] else {
                return None;
            };
            let metric = Metric::at(*first);
            let way = (
                (second.0 - first.0) * metric.east_m_per_degree,
                (second.1 - first.1) * METRES_PER_DEGREE,
            );
            let mouth = dug.cave.sections.first()?;
            Some(format!(
                "a {} at {:.6}, {:.6}, into {:.0} degrees, {:.1} m wide, {:.0} m deep, floor at {:.1} m",
                if dug.cave.has_floor { "cave" } else { "cave of the shore" },
                first.1,
                first.0,
                way.0.atan2(way.1).to_degrees().rem_euclid(360.0),
                mouth.half_m * 2.0,
                dug.cave.sections.len() as f64 * SECTION_M,
                mouth.floor_m,
            ))
        });
        let crags = self.crags.iter().map(|(place, crag)| {
            format!(
                "a {} at {:.6}, {:.6}, {:.1} m high, leaning to {:.0} degrees",
                if crag.stone == Stone::TidePool {
                    "tide pool"
                } else {
                    "crag"
                },
                place.1,
                place.0,
                crag.high_m,
                (crag.heading_rad + FRAC_PI_2)
                    .to_degrees()
                    .rem_euclid(360.0),
            )
        });
        caves.chain(crags).collect()
    }

    fn places(&self) -> impl Iterator<Item = Position> + '_ {
        let caves = self.caves.iter().filter_map(|dug| dug.places.first());
        caves
            .chain(self.crags.iter().map(|(place, _)| place))
            .copied()
    }

    fn is_clear_of_others(&self, at: Position, by_m: f64) -> bool {
        let metric = Metric::at(at);
        self.places()
            .all(|other| metric.distance_m(at, other) > by_m)
    }

    /// Those of a tile, if it is fine enough to show them.
    pub fn in_tile(&self, id: TileId) -> (Vec<Cave>, Vec<Crag>) {
        if id.level < COARSEST_LEVEL {
            return (Vec::new(), Vec::new());
        }
        let bounds = id.bounds();
        let (west, south) = (bounds.west_rad.to_degrees(), bounds.south_rad.to_degrees());
        let (wide, high) = (
            bounds.width_rad().to_degrees(),
            bounds.height_rad().to_degrees(),
        );
        let share = |at: Position| [(at.0 - west) / wide, (at.1 - south) / high];
        let is_here = |at: Position| share(at).iter().all(|share| (0.0..1.0).contains(share));
        let caves = self
            .caves
            .iter()
            .filter(|dug| dug.places.first().is_some_and(|at| is_here(*at)));
        let caves = caves.map(|dug| {
            let mut cave = dug.cave.clone();
            for (section, at) in cave.sections.iter_mut().zip(&dug.places) {
                section.at = share(*at);
            }
            cave
        });
        let crags = self.crags.iter().filter(|(place, _)| is_here(*place));
        (
            caves.collect(),
            crags
                .map(|(place, crag)| Crag {
                    at: share(*place),
                    ..*crag
                })
                .collect(),
        )
    }
}

impl City<'_> {
    /// Finds places for the caves and crags that the region file names, and for as many
    /// beside its trails as it says. They keep off its roads and `buildings`.
    pub fn rocks(&self, specs: &[RockSpec], ground: &dyn Heights, buildings: &[Row]) -> Rocks {
        let mut rocks = Rocks::default();
        for (index, spec) in specs.iter().enumerate() {
            let seed = 101 + index as u32 * 7;
            match *spec {
                RockSpec::Cave {
                    at,
                    half_m,
                    high_m,
                    deep_m,
                    sill_m,
                } => {
                    let wanted = Wanted {
                        half_m,
                        high_m,
                        deep_m,
                        sill_m,
                        leans_m: 1.2,
                        thick_m: 1.5,
                        seed,
                    };
                    rocks.caves.extend(dig_near(ground, at, &wanted));
                }
                RockSpec::Crag {
                    at,
                    half_m,
                    high_m,
                    edge_m,
                } => {
                    let size = (half_m, high_m, edge_m);
                    let made = (Stone::Sandstone, seed);
                    rocks.crags.extend(stand(ground, at, size, made));
                }
                RockSpec::Shore {
                    at,
                    heading_deg,
                    size_m,
                    is_shut,
                } => {
                    let heading = heading_deg.to_radians();
                    let dug = rise_from_the_sea(ground, at, heading, size_m, (is_shut, seed));
                    rocks.caves.extend(dug);
                }
                RockSpec::TidePools { at, count, reach_m } => {
                    let laid = lay_pools(ground, at, (count, reach_m), seed);
                    rocks.crags.extend(laid);
                }
                RockSpec::ByTrails { apart_m } => {
                    self.rocks_by_trails(&mut rocks, apart_m, ground, buildings);
                }
            }
        }
        rocks
    }

    fn rocks_by_trails(
        &self,
        rocks: &mut Rocks,
        apart_m: f64,
        ground: &dyn Heights,
        buildings: &[Row],
    ) {
        let boxes: Vec<Box2> = buildings.iter().filter_map(row_box).collect();
        let is_open = |at: Position| {
            let metric = Metric::at(at);
            let (east, north) = (
                FROM_BUILDING_M / metric.east_m_per_degree,
                FROM_BUILDING_M / METRES_PER_DEGREE,
            );
            let about = Box2 {
                west: at.0 - east,
                south: at.1 - north,
                east: at.0 + east,
                north: at.1 + north,
            };
            let near = |a: Position, b: Position, by_m: f64| {
                // Most lie far off, which the longitude shows at once.
                let off_m = by_m / metric.east_m_per_degree;
                a.0.min(b.0) - off_m < at.0
                    && a.0.max(b.0) + off_m > at.0
                    && from_line_m(&metric, at, a, b) < by_m
            };
            let by_a_road = self.ways.iter().any(|way| {
                let by_m = f64::from(way.width_m) * 0.5
                    + if way.kind == RoadKind::Path {
                        FROM_TRAIL_M.0 - 2.0
                    } else {
                        FROM_ROAD_M
                    };
                way.points
                    .windows(2)
                    .any(|pair| matches!(pair, [a, b] if near(*a, *b, by_m)))
            });
            !by_a_road && !boxes.iter().any(|building| building.touches(&about))
        };
        let mut number = 0_u32;
        for way in self.ways.iter().filter(|way| way.kind == RoadKind::Path) {
            let mut since_m = 0.0;
            for pair in way.points.windows(2) {
                let [a, b] = pair else { continue };
                let metric = Metric::at(*a);
                since_m += metric.distance_m(*a, *b);
                if since_m < apart_m * 0.1 {
                    continue;
                }
                since_m = 0.0;
                if ground
                    .sample(b.1, b.0)
                    .is_none_or(|high_m| high_m < LOWEST_M)
                    || !rocks.is_clear_of_others(*b, apart_m)
                {
                    continue;
                }
                number += 1;
                let mut draws = SeededRng::new(u64::from(number)).fork(0x0CA7E);
                // The first of a few places that will do.
                (0..14).any(|_| {
                    let turn = draws.range(0.0, TAU);
                    let away_m = draws.range(FROM_TRAIL_M.0, FROM_TRAIL_M.1);
                    let way = step_of(turn);
                    let at = Site::new(ground, *b).position((way.0 * away_m, way.1 * away_m));
                    let seed = draws.next_u64() as u32 >> 8;
                    let kind = draws.next_f64();
                    if kind < 0.22 {
                        let long_m = draws.range(2.8, 4.8);
                        let size = [long_m, long_m * draws.range(0.7, 0.95)];
                        let (edge_m, over_m) = (draws.range(2.1, 2.6), draws.range(1.8, 3.4));
                        let size = (size, edge_m + over_m, edge_m);
                        let crag = stand(ground, at, size, (Stone::Sandstone, seed));
                        let Some(crag) = crag.filter(|_| is_open(at)) else {
                            return false;
                        };
                        rocks.crags.push(crag);
                        return true;
                    }
                    // Half are caves that go in, and half are shelters under a wide brow.
                    let is_wide = kind > 0.6;
                    let wanted = Wanted {
                        half_m: if is_wide {
                            draws.range(3.4, 5.4)
                        } else {
                            draws.range(1.5, 2.3)
                        },
                        high_m: draws.range(2.5, 3.2),
                        deep_m: if is_wide {
                            draws.range(5.0, 7.5)
                        } else {
                            draws.range(11.0, 30.0)
                        },
                        sill_m: if draws.chance(0.35) {
                            draws.range(0.9, 1.9)
                        } else {
                            0.0
                        },
                        leans_m: draws.range(0.8, 2.0),
                        thick_m: draws.range(1.2, 1.7),
                        seed,
                    };
                    let dug = dig(&Site::new(ground, at), (0.0, 0.0), &wanted)
                        .filter(|dug| is_in_one_tile(&dug.places, wanted.half_m + wanted.thick_m))
                        .filter(|dug| dug.places.iter().step_by(6).all(|at| is_open(*at)));
                    let is_dug = dug.is_some();
                    rocks.caves.extend(dug);
                    is_dug
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ground that rises to the north by so much, from 100 m at the equator, and level south
    /// of there.
    struct Slope(f64);

    impl Heights for Slope {
        fn sample(&self, latitude_deg: f64, _: f64) -> Option<f32> {
            Some((100.0 + (latitude_deg * METRES_PER_DEGREE).max(0.0) * self.0) as f32)
        }
    }

    const PLAIN: Wanted = Wanted {
        half_m: 2.0,
        high_m: 2.8,
        deep_m: 16.0,
        sill_m: 0.0,
        leans_m: 1.0,
        thick_m: 1.4,
        seed: 5,
    };

    /// A place in the middle of one of the finest tiles, on the equator but for a little.
    fn middle() -> Position {
        let id = TileId::containing(FINEST_LEVEL, 1e-4, 0.5);
        let center = id.bounds().center();
        (center.longitude_rad.to_degrees(), 60.0 / METRES_PER_DEGREE)
    }

    #[test]
    fn a_cave_goes_into_a_slope_that_covers_it_and_into_no_other() {
        let steep = Slope(0.65);
        let dug = dig(&Site::new(&steep, middle()), (0.0, 0.0), &PLAIN).unwrap();
        let sections = &dug.cave.sections;
        assert!(sections[0].thick_m > 0.0 && sections.last().unwrap().thick_m == 0.0);
        // Uphill, which is north.
        assert!(dug.places.last().unwrap().1 > dug.places[0].1);
        assert!((sections[0].floor_m - 139.03).abs() < 0.1, "{sections:?}");
        let gentle = Slope(0.2);
        assert!(dig(&Site::new(&gentle, middle()), (0.0, 0.0), &PLAIN).is_none());
        // Nobody could walk up to it.
        let cliff = Slope(1.2);
        assert!(dig(&Site::new(&cliff, middle()), (0.0, 0.0), &PLAIN).is_none());
    }

    #[test]
    fn only_the_finer_tile_a_rock_is_in_holds_it() {
        let steep = Slope(0.65);
        let rocks = Rocks {
            caves: vec![dig(&Site::new(&steep, middle()), (0.0, 0.0), &PLAIN).unwrap()],
            crags: Vec::new(),
        };
        let at = middle();
        let tile = |level: u8| TileId::containing(level, at.1.to_radians(), at.0.to_radians());
        let (caves, crags) = rocks.in_tile(tile(FINEST_LEVEL));
        assert!(caves.len() == 1 && crags.is_empty());
        let [u, v] = caves[0].sections[0].at;
        assert!((0.0..1.0).contains(&u) && (0.0..1.0).contains(&v));
        assert_eq!(rocks.in_tile(tile(COARSEST_LEVEL)).0.len(), 1);
        assert!(rocks.in_tile(tile(COARSEST_LEVEL - 1)).0.is_empty());
        let id = tile(FINEST_LEVEL);
        let beside = TileId::new(id.level, id.x + 1, id.y).unwrap();
        assert!(rocks.in_tile(beside).0.is_empty());
    }

    #[test]
    fn tide_pools_lie_between_the_tides_and_apart() {
        /// A beach that rises to the north, a metre in ten.
        struct Beach;
        impl Heights for Beach {
            fn sample(&self, latitude_deg: f64, _: f64) -> Option<f32> {
                Some((latitude_deg * METRES_PER_DEGREE * 0.1 - 5.0) as f32)
            }
        }
        let laid = lay_pools(&Beach, middle(), (8, 40.0), 4);
        assert_eq!(laid.len(), 8);
        let metric = Metric::at(middle());
        for (index, (at, crag)) in laid.iter().enumerate() {
            assert!((POOLS_AT_M.0..POOLS_AT_M.1).contains(&crag.base_m));
            assert_eq!(crag.stone, Stone::TidePool);
            let others = laid.iter().take(index);
            assert!(
                others
                    .into_iter()
                    .all(|(other, _)| metric.distance_m(*at, *other) > 4.3)
            );
        }
        assert!(
            lay_pools(&Slope(0.3), middle(), (8, 40.0), 4).is_empty(),
            "far over the sea"
        );
    }

    #[test]
    fn a_crag_leans_out_to_where_the_ground_falls() {
        let slope = Slope(0.3);
        let made = (Stone::Sandstone, 3);
        let size = ([4.0, 3.0], 5.0, 2.3);
        let (_, crag) = stand(&slope, middle(), size, made).unwrap();
        // It rises to the north, so the long side goes east and north is left of that.
        assert!((crag.heading_rad - FRAC_PI_2).abs() < 0.01);
        assert!(crag.foot_aside > 0.0);
        assert!(stand(&Slope(0.9), middle(), size, made).is_none());
    }
}
