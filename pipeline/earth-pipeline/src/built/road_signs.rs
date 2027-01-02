//! Signs beside the roads that warn of what is ahead, which the source does not have: a bend, a
//! steep hill, a road that goes nowhere, a school, and the way to a hospital.

use super::picnics::{Plan, bound};
use super::{City, Position, Row, Shape, chance, inside, point, seed_of, shape, text, to_stretch};
use ow_built::{FittingKind, OutdoorKind, RoadKind, Standing};
use std::collections::HashMap;
use std::f64::consts::TAU;

/// How far apart a road is looked at, in metres.
const STEP_M: f64 = 10.0;
/// How far before what it warns of a sign stands, in metres, and how far apart two are at least.
const AHEAD_STEPS: usize = 4;
const APART_M: f64 = 90.0;
/// Within how many steps a road turns by how much for a sign, in radians.
const BEND_STEPS: usize = 6;
const BEND_RAD: f64 = 1.3;
/// Over how many steps a road falls by what share for a sign.
const HILL_STEPS: usize = 6;
const HILL_SHARE: f32 = 0.1;
/// How long a road is that ends with no other, from and to, for a sign at its start, in metres.
const DEAD_END_M: (f64, f64) = (70.0, 600.0);
/// How far beyond the edge of the road the post is, in metres, and how far it keeps from other
/// roads and from walls.
const OFF_EDGE_M: f64 = 0.95;
const OFF_OTHERS_M: f64 = 0.4;
/// How near a school or a hospital a road runs for a sign, in metres.
const BY_A_SCHOOL_M: f64 = 35.0;
const BY_A_HOSPITAL_M: f64 = 60.0;
/// How likely there is a sign for deer or a slippery road at a place on a road up a hill.
const WILD_SHARE: f64 = 0.02;
/// How much such a road rises at least.
const WILD_RISE: f32 = 0.05;

/// Land that signs are put up for, in metres.
struct Meant {
    /// From where to where it goes, in metres.
    east: Plan,
    north: Plan,
    outline: Vec<Plan>,
    is_school: bool,
}

/// A post to be: what it holds, where, and the compass direction its front looks, in radians.
type Post = (OutdoorKind, Plan, f64);

fn turn_between(a: f64, b: f64) -> f64 {
    let turn = (b - a).rem_euclid(TAU);
    if turn > TAU * 0.5 { turn - TAU } else { turn }
}

impl City<'_> {
    /// Puts signs beside the roads, from land use rows. Call once the buildings, the roads and
    /// everything else that stands about are in.
    pub fn add_road_signs(&mut self, land_use: &[Row]) {
        let mut meant = Vec::new();
        for row in land_use {
            let is_school = match text(row, "class") {
                Some("school") => true,
                Some("hospital") => false,
                _ => continue,
            };
            if let Some(Shape::Areas(areas)) = shape(row) {
                for ring in areas.iter().filter_map(|rings| rings.first()) {
                    let outline: Vec<Plan> =
                        ring.iter().map(|at| self.metric.metres(*at)).collect();
                    meant.push(Meant {
                        east: bound(&outline, |at| at.0),
                        north: bound(&outline, |at| at.1),
                        outline,
                        is_school,
                    });
                }
            }
        }
        // How many roads come to each end.
        let key = |at: &Position| ((at.0 * 1e6).round() as i64, (at.1 * 1e6).round() as i64);
        let mut meet: HashMap<(i64, i64), u32> = HashMap::new();
        for way in self.ways.iter().filter(|way| way.kind != RoadKind::Path) {
            for at in &way.points {
                *meet.entry(key(at)).or_default() += 1;
            }
        }
        let mut posts: Vec<Post> = Vec::new();
        for way in &self.ways {
            let is_street = matches!(
                way.kind,
                RoadKind::Major | RoadKind::Minor | RoadKind::Residential
            );
            if !is_street || way.on_pier || !way.bridges.is_empty() || way.round.is_some() {
                continue;
            }
            let ends_alone = |at: Option<&Position>| {
                at.is_some_and(|at| meet.get(&key(at)).copied().unwrap_or(0) < 2)
            };
            let line: Vec<Plan> = way
                .points
                .iter()
                .map(|at| self.metric.metres(*at))
                .collect();
            let half_m = f64::from(way.width_m) * 0.5;
            let is_dead_end = (
                ends_alone(way.points.last()),
                ends_alone(way.points.first()),
            );
            self.signs_along(&line, half_m, (is_dead_end.0, &meant), &mut posts);
            if !way.one_way {
                let back: Vec<Plan> = line.into_iter().rev().collect();
                self.signs_along(&back, half_m, (is_dead_end.1, &meant), &mut posts);
            }
        }
        // By where they are: what is so near is in the same square or in one beside it.
        let mut kept: HashMap<(i64, i64), Vec<(Plan, f64)>> = HashMap::new();
        for (kind, at, heading_rad) in posts {
            // One on the other side of the road is for those who come the other way.
            let (x, y) = (
                (at.0 / APART_M).floor() as i64,
                (at.1 / APART_M).floor() as i64,
            );
            let mut near = (x - 1..=x + 1)
                .flat_map(|x| (y - 1..=y + 1).map(move |y| (x, y)))
                .filter_map(|square| kept.get(&square))
                .flatten();
            let is_apart = near.all(|(other, theirs_rad)| {
                (theirs_rad - heading_rad).cos() < 0.5
                    || (other.0 - at.0).hypot(other.1 - at.1) > APART_M * 0.5
            });
            if is_apart && self.has_room_for_a_post(at) {
                kept.entry((x, y)).or_default().push((at, heading_rad));
                let place = self.metric.position(at);
                self.standing.push(Standing {
                    kind: FittingKind::Outdoor(kind),
                    point: point(place),
                    base_m: self.standing_m(place),
                    heading_rad: Some(heading_rad),
                });
                self.summary.standing += 1;
                self.summary.road_signs += 1;
            }
        }
    }

    /// Finds what those who drive along a line are told of, on their right.
    fn signs_along(
        &self,
        line: &[Plan],
        half_m: f64,
        (is_dead_end, meant): (bool, &[Meant]),
        posts: &mut Vec<Post>,
    ) {
        // A city has thousands of schools, and a road is by one or two.
        let (east, north) = (bound(line, |at| at.0), bound(line, |at| at.1));
        let beside_m = BY_A_SCHOOL_M.max(BY_A_HOSPITAL_M);
        let is_past =
            |line: Plan, other: Plan| other.1 < line.0 - beside_m || other.0 > line.1 + beside_m;
        let meant = meant
            .iter()
            .filter(|meant| !is_past(east, meant.east) && !is_past(north, meant.north));
        let meant: Vec<&Meant> = meant.collect();
        // Places a step apart, and which way the road goes at each.
        let mut steps: Vec<(Plan, f64)> = Vec::new();
        let mut left_m = 0.0;
        for pair in line.windows(2) {
            let [a, b] = pair else { continue };
            let way = (b.0 - a.0, b.1 - a.1);
            let long_m = way.0.hypot(way.1);
            while left_m < long_m {
                let share = left_m / long_m;
                steps.push((
                    (a.0 + way.0 * share, a.1 + way.1 * share),
                    way.0.atan2(way.1),
                ));
                left_m += STEP_M;
            }
            left_m -= long_m;
        }
        let ground = |at: Plan| self.ground_m(self.metric.position(at));
        let Some((first, _)) = steps.first().copied() else {
            return;
        };
        let seed = seed_of(self.metric.position(first));
        let long_m = steps.len() as f64 * STEP_M;
        let mut last_at = None;
        for (number, (at, way_rad)) in steps.iter().enumerate() {
            if last_at.is_some_and(|last| (number - last) as f64 * STEP_M < APART_M) {
                continue;
            }
            let ahead = |more: usize| steps.get(number + more);
            let bends = || {
                let parts = steps.get(number + AHEAD_STEPS..=number + AHEAD_STEPS + BEND_STEPS)?;
                let turned = parts.windows(2).map(|pair| match pair {
                    [a, b] => turn_between(a.1, b.1).abs(),
                    _ => 0.0,
                });
                (turned.sum::<f64>() > BEND_RAD).then_some(OutdoorKind::BendsSign)
            };
            let falls = || {
                let (from, to) = (ahead(AHEAD_STEPS)?, ahead(AHEAD_STEPS + HILL_STEPS)?);
                let share = (ground(from.0) - ground(to.0)) / (HILL_STEPS as f64 * STEP_M) as f32;
                (share > HILL_SHARE).then_some(OutdoorKind::SteepHillSign)
            };
            let goes_nowhere = || {
                let is_meant =
                    is_dead_end && number == 1 && (DEAD_END_M.0..DEAD_END_M.1).contains(&long_m);
                is_meant.then_some(OutdoorKind::DeadEndSign)
            };
            let is_by = |meant: &Meant, within_m: f64| {
                let mut ends = meant.outline.iter().zip(meant.outline.iter().skip(1));
                inside(&meant.outline, *at)
                    || ends.any(|(a, b)| to_stretch(*at, *a, *b).0 < within_m)
            };
            let drawn = chance(seed, number as u64);
            let belongs = || {
                let found = meant.iter().find(|meant| {
                    is_by(
                        meant,
                        if meant.is_school {
                            BY_A_SCHOOL_M
                        } else {
                            BY_A_HOSPITAL_M
                        },
                    )
                })?;
                Some(match (found.is_school, drawn) {
                    (false, _) => OutdoorKind::HospitalSign,
                    (true, ..0.6) => OutdoorKind::SchoolSign,
                    (true, ..0.8) => OutdoorKind::FlashingBeacon,
                    (true, _) => OutdoorKind::WalkersAheadSign,
                })
            };
            let wild = || {
                let to = ahead(HILL_STEPS)?;
                let share =
                    (ground(*at) - ground(to.0)).abs() / (HILL_STEPS as f64 * STEP_M) as f32;
                let is_drawn = drawn < WILD_SHARE && share > WILD_RISE;
                is_drawn.then_some(if drawn < WILD_SHARE * 0.5 {
                    OutdoorKind::DeerSign
                } else {
                    OutdoorKind::SlipperySign
                })
            };
            let found = goes_nowhere()
                .or_else(belongs)
                .or_else(bends)
                .or_else(falls)
                .or_else(wild);
            if let Some(kind) = found {
                let (sin, cos) = way_rad.sin_cos();
                let aside_m = half_m + OFF_EDGE_M;
                let post = (at.0 + cos * aside_m, at.1 - sin * aside_m);
                posts.push((kind, post, way_rad + TAU * 0.5));
                last_at = Some(number);
            }
        }
    }

    fn has_room_for_a_post(&self, at: Plan) -> bool {
        let place = self.metric.position(at);
        let there = self.in_the_way(((at.0, at.0), (at.1, at.1)));
        self.within(place)
            && there.is_clear(at, 0.0, (OFF_OTHERS_M, OFF_OTHERS_M, OFF_OTHERS_M))
            && self
                .taken_in(((at.0, at.0), (at.1, at.1)))
                .iter()
                .all(|(other, theirs_m)| (other.0 - at.0).hypot(other.1 - at.1) > theirs_m + 0.8)
            && !self.is_on_water(place)
    }
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::{at, square};
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    #[test]
    fn a_road_by_a_school_has_signs_on_the_right_of_who_comes() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let mut wkb = vec![1, 2, 0, 0, 0, 2, 0, 0, 0];
        for east_m in [-300.0, 300.0] {
            let end = at(east_m, 0.0);
            wkb.extend(end.0.to_le_bytes());
            wkb.extend(end.1.to_le_bytes());
        }
        let text = |value: &str| Value::Text(value.to_owned());
        city.add_segments(&[vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            ("subtype".to_owned(), text("road")),
            ("class".to_owned(), text("residential")),
        ]]);
        city.add_road_signs(&[square("school", (0.0, 60.0), 40.0)]);
        let middle = city.metric.metres(at(0.0, 0.0));
        let mut sides = (0, 0);
        for sign in &city.standing {
            let here = (sign.point.longitude_deg, sign.point.latitude_deg);
            let north_m = city.metric.metres(here).1 - middle.1;
            // Whoever drives west has the north on the right, and a sign there looks east.
            let looks_east = sign.heading_rad.map(f64::sin).unwrap();
            assert!(looks_east * north_m.signum() > 0.99, "{sign:?}");
            if north_m > 0.0 {
                sides.0 += 1
            } else {
                sides.1 += 1
            }
        }
        assert!(sides.0 > 0 && sides.1 > 0, "{sides:?}");
    }
}
