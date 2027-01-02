//! What stands, lies and grows in the hills, which the source does not have: cages of rock and
//! nets where a road is cut into a slope, posts where the ground falls away beside it, masts,
//! tanks and lookouts on the summits, and brush, dens and dead trees between them.
//!
//! All of it is our estimate. It is worked out from how the ground rises and falls, and it
//! keeps away from houses, so that streets with many of them have none of it.

use super::picnics::{InTheWay, Plan};
use super::shore_things::reach_m;
use super::{City, chance, point, seed_of};
use ow_built::{FittingKind, OutdoorKind, RoadKind, Standing};
use std::f64::consts::{PI, TAU};

/// How far apart the places beside a road are that may have something, in metres, and the share
/// of them that do.
const ALONG_ROAD_M: f64 = 45.0;
const ROAD_SHARE: f64 = 0.8;
/// From and to how far beyond the edge of a road its bank is measured, in metres.
const BANK_M: (f64, f64) = (1.5, 8.0);
/// How steep the bank is at least that rises or falls beside a road, as a share.
const RISES: f32 = 0.28;
const FALLS: f32 = -0.25;
/// How far beyond the edge of a road the front of a thing is, in metres, and how far any wall is
/// from it at least.
const OFF_EDGE_M: f64 = 1.1;
const ROAD_OFF_WALLS_M: f64 = 6.0;
/// How far apart the places in the open hills are that may have something, in metres, and the
/// share of them that do.
const OPEN_STEP_M: f64 = 95.0;
const OPEN_SHARE: f64 = 0.6;
/// How far from any wall and from the middle of any road the open hills begin, in metres.
const OPEN_OFF_WALLS_M: f64 = 45.0;
const OPEN_OFF_ROADS_M: f64 = 18.0;
/// The ground must differ by so much, in metres, within so many metres of a place for it to be
/// in the hills, and be so high over the sea.
const HILLY_M: f32 = 7.0;
const HILLY_WITHIN_M: f64 = 55.0;
const HILLS_FROM_M: f32 = 12.0;
/// The steepest slope plants stand on, and the steepest for what lies and stands, as shares.
const PLANTS_TO: f32 = 0.55;
const THINGS_TO: f32 = 0.2;
/// How far apart summits are looked for, how far each look goes, and how far apart two are at
/// least, in metres.
const SUMMIT_STEP_M: f64 = 220.0;
const CLIMB_M: f64 = 18.0;
const CLIMBS: usize = 40;
const SUMMITS_APART_M: f64 = 160.0;
/// How much lower the ground is this far from a summit, in metres.
const SUMMIT_RING_M: f64 = 110.0;
const SUMMIT_OVER_M: f32 = 11.0;
/// How far from a summit its things are, in metres, and how many places are tried for each.
const ROUND_A_SUMMIT_M: f64 = 24.0;
const TRIES: u64 = 30;

/// A kind and how likely it is against the others of its place.
type Shares = &'static [(f64, OutdoorKind)];

/// Where the ground rises beside a road.
const UNDER_A_BANK: Shares = &[
    (0.22, OutdoorKind::CagesOfRock),
    (0.2, OutdoorKind::RockFallNet),
    (0.16, OutdoorKind::TimberCribWall),
    (0.14, OutdoorKind::FallingRocksSign),
    (0.1, OutdoorKind::SandbagChannel),
    (0.08, OutdoorKind::CoveredSlope),
    (0.05, OutdoorKind::UphillStepsOfLogs),
    (0.05, OutdoorKind::HeapOfCutBrush),
    (0.03, OutdoorKind::WoodChipper),
];
/// Where it falls away.
const OVER_A_DROP: Shares = &[
    (0.55, OutdoorKind::WhiteRoadPosts),
    (0.13, OutdoorKind::PipeDownASlope),
    (0.1, OutdoorKind::WayOutInAFireSign),
    (0.08, OutdoorKind::BoxOfFireTools),
    (0.08, OutdoorKind::SirenOnAPole),
    (0.06, OutdoorKind::RestingStones),
];
/// What grows in the open, on any slope but the steepest.
const GROWS: Shares = &[
    (0.15, OutdoorKind::CoyoteBrush),
    (0.14, OutdoorKind::TallDryGrass),
    (0.12, OutdoorKind::WildBuckwheat),
    (0.11, OutdoorKind::WildMustard),
    (0.1, OutdoorKind::ToyonWithBerries),
    (0.1, OutdoorKind::StickyMonkeyFlowers),
    (0.08, OutdoorKind::BlueLupins),
    (0.06, OutdoorKind::WildCucumberVine),
    (0.05, OutdoorKind::BurntTree),
    (0.05, OutdoorKind::BoulderAndGrasses),
    (0.04, OutdoorKind::OakSeedlingInATube),
];
/// What lies and stands in the open, where it is not too steep.
const LIES: Shares = &[
    (0.16, OutdoorKind::CoyoteDen),
    (0.14, OutdoorKind::BoulderWithChalkMarks),
    (0.13, OutdoorKind::StoneWithGrindingHoles),
    (0.12, OutdoorKind::FallenOakOverAStream),
    (0.1, OutdoorKind::BleachedSkull),
    (0.09, OutdoorKind::RestingStones),
    (0.08, OutdoorKind::HeapOfCutBrush),
    (0.07, OutdoorKind::RopeSwingTree),
    (0.06, OutdoorKind::WaterOverRocks),
    (0.05, OutdoorKind::WellHead),
    (0.04, OutdoorKind::OilPump),
];
/// The share of places that have one of the latter, if it is not too steep.
const LIES_SHARE: f64 = 0.3;

/// The largest thing of a summit.
const ON_A_SUMMIT: Shares = &[
    (0.2, OutdoorKind::RadioMast),
    (0.17, OutdoorKind::TankOnAHill),
    (0.14, OutdoorKind::FireLookout),
    (0.13, OutdoorKind::StoneOfTheSummit),
    (0.1, OutdoorKind::DomeForStars),
    (0.1, OutdoorKind::SmallWindTurbine),
    (0.08, OutdoorKind::TankForHelicopters),
    (0.08, OutdoorKind::SunFollowingPanels),
];
/// What is round it.
const BY_A_SUMMIT: [OutdoorKind; 9] = [
    OutdoorKind::HutForAMast,
    OutdoorKind::WeatherStation,
    OutdoorKind::RestingStones,
    OutdoorKind::MapCastInBronze,
    OutdoorKind::BoxWithAVisitorsBook,
    OutdoorKind::LookerForACoin,
    OutdoorKind::SunFollowingPanels,
    OutdoorKind::SirenOnAPole,
    OutdoorKind::StoneOfTheSummit,
];
const MOST_BY_A_SUMMIT: usize = 3;

fn pick(shares: Shares, share: f64) -> Option<OutdoorKind> {
    super::shore_things::pick(shares, share)
}

impl City<'_> {
    /// Puts things beside the roads that are cut into slopes, on the summits and in the open
    /// hills. Call once the buildings, the roads and everything else that stands about are in.
    pub fn add_hill_things(&mut self) {
        self.shore_up_roads();
        self.crown_summits();
        self.strew_hills();
    }

    /// The height of the ground at a place in metres.
    fn height_m(&self, at: Plan) -> f32 {
        self.ground_m(self.metric.position(at))
    }

    /// The lowest and the highest ground at eight places so far round one, in metres.
    fn heights_round(&self, at: Plan, far_m: f64) -> (f32, f32) {
        let round = (0..8).map(|part| {
            let (sin, cos) = (f64::from(part) * TAU / 8.0).sin_cos();
            self.height_m((at.0 + sin * far_m, at.1 + cos * far_m))
        });
        round.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), here| {
            (low.min(here), high.max(here))
        })
    }

    /// Stands a thing on a slope, on the lowest of the ground under it, so that no side of it
    /// hangs in the air.
    fn stand_on_slope(&mut self, kind: OutdoorKind, at: Plan, heading_rad: f64) {
        let place = self.metric.position(at);
        let (long, deep, _) = kind.size_m();
        let lowest_m = self.heights_round(at, long.min(deep) * 0.35).0;
        self.standing.push(Standing {
            kind: FittingKind::Outdoor(kind),
            point: point(place),
            base_m: self.standing_m(place).min(lowest_m),
            heading_rad: Some(heading_rad),
        });
        self.summary.standing += 1;
        self.summary.set_out += 1;
    }

    /// Whether a place is free for a thing on a slope no steeper than `steepest`.
    fn can_lie(
        &self,
        (there, taken): (&InTheWay, &[(Plan, f64)]),
        kind: OutdoorKind,
        at: Plan,
        (steepest, off_ways_m, off_walls_m): (f32, f64, f64),
    ) -> bool {
        let place = self.metric.position(at);
        let reach_m = reach_m(FittingKind::Outdoor(kind));
        let (low_m, high_m) = self.heights_round(at, 4.0);
        self.within(place)
            && (high_m - low_m) / 8.0 < steepest
            && (taken.iter())
                .all(|(other, m)| (other.0 - at.0).hypot(other.1 - at.1) > reach_m + m + 0.5)
            && there.is_clear(at, reach_m, (off_ways_m, off_ways_m, off_walls_m))
            && !self.on_pier(place)
            && !self.is_on_a_ground(place)
            && !self.is_on_water(place)
    }

    /// Holds the banks beside the roads and marks where the ground falls away.
    fn shore_up_roads(&mut self) {
        let mut places: Vec<(Plan, Plan, f64)> = Vec::new();
        for way in &self.ways {
            let is_street = matches!(
                way.kind,
                RoadKind::Major | RoadKind::Minor | RoadKind::Residential
            );
            if !is_street || way.on_pier || !way.bridges.is_empty() || way.round.is_some() {
                continue;
            }
            let mut left_m = ALONG_ROAD_M * 0.5;
            for pair in way.points.windows(2) {
                let [a, b] = [pair[0], pair[1]].map(|at| self.metric.metres(at));
                let long_m = (b.0 - a.0).hypot(b.1 - a.1);
                let along = ((b.0 - a.0) / long_m, (b.1 - a.1) / long_m);
                while left_m < long_m {
                    let at = (a.0 + along.0 * left_m, a.1 + along.1 * left_m);
                    places.push((at, along, f64::from(way.width_m) * 0.5));
                    left_m += ALONG_ROAD_M;
                }
                left_m -= long_m;
            }
        }
        for (at, along, half_m) in places {
            for side in [1.0, -1.0] {
                let out = (along.1 * side, -along.0 * side);
                let beyond = |m: f64| {
                    let out_m = half_m + m;
                    self.height_m((at.0 + out.0 * out_m, at.1 + out.1 * out_m))
                };
                let (near_m, far_m) = BANK_M;
                let slope = (beyond(far_m) - beyond(near_m)) / (far_m - near_m) as f32;
                let shares = match slope {
                    RISES.. => UNDER_A_BANK,
                    _ if slope < FALLS => OVER_A_DROP,
                    _ => continue,
                };
                let seed = seed_of(self.metric.position(at)).rotate_left(13) ^ side.to_bits();
                if chance(seed, 0) > ROAD_SHARE {
                    continue;
                }
                let Some(kind) = pick(shares, chance(seed, 1)) else {
                    continue;
                };
                let deep_m = kind.size_m().1;
                let out_m = half_m + OFF_EDGE_M + deep_m * 0.5;
                let spot = (at.0 + out.0 * out_m, at.1 + out.1 * out_m);
                let reach = reach_m(FittingKind::Outdoor(kind));
                let round = self.square(spot, ROAD_OFF_WALLS_M + reach);
                let there = self.in_the_way(round);
                let taken = self.taken_in(round);
                // Its own road is as near as it is meant to be, and no other is nearer.
                let is_free = there.is_clear(spot, deep_m * 0.5, (1.0, 0.6, ROAD_OFF_WALLS_M))
                    && (taken.iter())
                        .all(|(other, m)| (other.0 - spot.0).hypot(other.1 - spot.1) > reach + m)
                    && self.within(self.metric.position(spot))
                    && !self.is_on_a_ground(self.metric.position(spot));
                if is_free {
                    // A sign is read along the road, everything else looks to it.
                    let heading_rad = if kind == OutdoorKind::FallingRocksSign {
                        (-along.0 * side).atan2(-along.1 * side)
                    } else {
                        (-out.0).atan2(-out.1)
                    };
                    self.stand_on_slope(kind, spot, heading_rad);
                }
            }
        }
    }

    fn square(&self, at: Plan, far: f64) -> (Plan, Plan) {
        ((at.0 - far, at.0 + far), (at.1 - far, at.1 + far))
    }

    /// Places so far apart all over the region, each shifted a little, with a number of its own.
    fn all_over(&self, step_m: f64) -> Vec<(Plan, u64)> {
        let (west, south) = (self.bounds.west_rad, self.bounds.south_rad);
        let (east, north) = (self.bounds.east_rad, self.bounds.north_rad);
        let low = (self.metric).metres((west.to_degrees(), south.to_degrees()));
        let high = (self.metric).metres((east.to_degrees(), north.to_degrees()));
        // Counted from the metric's own origin, so that it does not matter where a region ends.
        let steps = |low: f64, high: f64| (low / step_m).ceil() as i64..=(high / step_m) as i64;
        steps(low.0, high.0)
            .flat_map(|x| steps(low.1, high.1).map(move |y| (x, y)))
            .map(|(x, y)| {
                let middle = (x as f64 * step_m, y as f64 * step_m);
                let seed = seed_of(self.metric.position(middle)).rotate_left(23);
                let shift = |salt: u64| (chance(seed, salt) - 0.5) * step_m * 0.8;
                ((middle.0 + shift(0), middle.1 + shift(1)), seed)
            })
            .collect()
    }

    /// Finds the summits, and puts something on each and things round it.
    fn crown_summits(&mut self) {
        let mut summits: Vec<Plan> = Vec::new();
        for (from, _) in self.all_over(SUMMIT_STEP_M) {
            let mut at = from;
            if self.height_m(at) < HILLS_FROM_M {
                continue;
            }
            for _ in 0..CLIMBS {
                let here_m = self.height_m(at);
                let round = (0..8).map(|part| {
                    let (sin, cos) = (f64::from(part) * TAU / 8.0).sin_cos();
                    (at.0 + sin * CLIMB_M, at.1 + cos * CLIMB_M)
                });
                let best = round
                    .map(|next| (next, self.height_m(next)))
                    .max_by(|a, b| a.1.total_cmp(&b.1));
                match best {
                    Some((next, high_m)) if high_m > here_m => at = next,
                    _ => break,
                }
            }
            let is_new = (summits.iter())
                .all(|other| (other.0 - at.0).hypot(other.1 - at.1) > SUMMITS_APART_M);
            let falls_m = self.height_m(at) - self.heights_round(at, SUMMIT_RING_M).1;
            if is_new && falls_m > SUMMIT_OVER_M && self.within(self.metric.position(at)) {
                summits.push(at);
            }
        }
        for summit in summits {
            let round = self.square(summit, ROUND_A_SUMMIT_M + 12.0);
            let there = self.in_the_way(round);
            let mut taken = self.taken_in(round);
            if !there.is_wild() {
                continue;
            }
            let seed = seed_of(self.metric.position(summit)).rotate_left(37);
            let first = (chance(seed, 1) * BY_A_SUMMIT.len() as f64) as usize;
            let round_it = (BY_A_SUMMIT.iter().cycle().skip(first)).take(MOST_BY_A_SUMMIT);
            let things = (pick(ON_A_SUMMIT, chance(seed, 0)).into_iter()).chain(round_it.copied());
            for (number, kind) in (0..).zip(things) {
                let spot = (0..TRIES).find_map(|attempt| {
                    let draw = |salt: u64| chance(seed, (number * TRIES + attempt) * 2 + salt + 2);
                    // The largest as near the top as there is room, the others round it.
                    let most_m = ROUND_A_SUMMIT_M * if number == 0 { 0.5 } else { 1.0 };
                    let out_m = most_m * draw(0).sqrt();
                    let (sin, cos) = (draw(1) * TAU).sin_cos();
                    let at = (summit.0 + sin * out_m, summit.1 + cos * out_m);
                    self.can_lie((&there, &taken), kind, at, (THINGS_TO, 1.2, 6.0))
                        .then_some((at, sin.atan2(cos)))
                });
                if let Some((at, out_rad)) = spot {
                    // They look away from the top: to the view, or to who comes up.
                    self.stand_on_slope(kind, at, out_rad);
                    taken.push((at, reach_m(FittingKind::Outdoor(kind))));
                }
            }
        }
    }

    /// Puts brush, flowers, dens and dead trees in the open hills.
    fn strew_hills(&mut self) {
        for (at, seed) in self.all_over(OPEN_STEP_M) {
            if chance(seed, 2) > OPEN_SHARE || self.height_m(at) < HILLS_FROM_M {
                continue;
            }
            let (low_m, high_m) = self.heights_round(at, HILLY_WITHIN_M);
            if high_m - low_m < HILLY_M {
                continue;
            }
            let there = self.in_the_way(self.square(at, OPEN_OFF_WALLS_M));
            if !there.is_wild() || there.nearest_road_m(at) < OPEN_OFF_ROADS_M {
                continue;
            }
            let taken = self.taken_in(self.square(at, 12.0));
            let lies = (chance(seed, 3) < LIES_SHARE)
                .then(|| pick(LIES, chance(seed, 4)))
                .flatten()
                .map(|kind| (kind, THINGS_TO));
            let grows = pick(GROWS, chance(seed, 5)).map(|kind| (kind, PLANTS_TO));
            let found = [lies, grows]
                .into_iter()
                .flatten()
                .find(|(kind, steepest)| {
                    self.can_lie((&there, &taken), *kind, at, (*steepest, 1.0, 30.0))
                });
            if let Some((kind, _)) = found {
                self.stand_on_slope(kind, at, chance(seed, 6) * TAU - PI);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::METRES_PER_DEGREE;
    use super::*;
    use crate::built::helipads::tests::at;
    use crate::sources::sentinel2::Mosaic;
    use crate::sources::usgs::Heights;
    use ow_geo::GeoRect;

    /// One round hill, 120 m high and steep enough to be seen.
    struct Hill;

    impl Heights for Hill {
        fn sample(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
            let top = at(0.0, 0.0);
            let north_m = (latitude_deg - top.1) * METRES_PER_DEGREE;
            let east_m = (longitude_deg - top.0) * METRES_PER_DEGREE * top.1.to_radians().cos();
            let out_m = north_m.hypot(east_m);
            Some((20.0 + 120.0 * (-(out_m / 300.0).powi(2)).exp()) as f32)
        }
    }

    #[test]
    fn a_hill_has_something_on_its_summit_and_brush_on_its_sides_and_flat_land_has_none() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Hill, &scene);
        city.add_hill_things();
        let top = city.metric.metres(at(0.0, 0.0));
        let mut by_the_top = 0;
        for thing in &city.standing {
            let place = (thing.point.longitude_deg, thing.point.latitude_deg);
            let here = city.metric.metres(place);
            let out_m = (here.0 - top.0).hypot(here.1 - top.1);
            assert!(out_m < 700.0, "{thing:?} {out_m}");
            // None of it hangs over the ground.
            assert!(thing.base_m <= city.ground_m(place) + 0.01, "{thing:?}");
            let FittingKind::Outdoor(kind) = thing.kind else {
                continue;
            };
            let is_of_the_top = (ON_A_SUMMIT.iter()).any(|(_, it)| *it == kind);
            by_the_top += usize::from(is_of_the_top && out_m < ROUND_A_SUMMIT_M + 5.0);
        }
        assert!(by_the_top >= 1, "{:?}", city.standing);
        assert!(city.standing.len() > 25, "{}", city.standing.len());
    }
}
