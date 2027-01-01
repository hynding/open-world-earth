//! What stands beside freeways, which the source does not have: call boxes, mile posts, rails,
//! rows of reflectors, boards with messages, and where the road parts, a sign and barrels of sand.

use super::picnics::Plan;
use super::{City, Way, chance, inside, seed_of};
use ow_built::{FittingKind, OutdoorKind, RoadKind};
use std::f64::consts::{FRAC_PI_2, PI};

/// How far apart a freeway is looked at, in metres.
const STEP_M: f64 = 20.0;
/// How far beyond its edge the near side of a thing is, in metres.
const OFF_EDGE_M: f64 = 1.0;
/// How far a thing keeps from other roads and from walls, in metres.
const OFF_OTHERS_M: f64 = 0.5;
/// How often each is at a step, in the order they are drawn.
const BESIDE: [(OutdoorKind, f64); 7] = [
    (OutdoorKind::FreewayCallBox, 0.05),
    (OutdoorKind::MilePost, 0.1),
    (OutdoorKind::ReflectorPosts, 0.14),
    (OutdoorKind::GuardRailEnd, 0.06),
    (OutdoorKind::ShreddedTyre, 0.05),
    (OutdoorKind::MessageBoard, 0.012),
    (OutdoorKind::ScatteredLitter, 0.06),
];
/// How far behind a parting its barrels are looked for at most, in metres, how much free ground
/// there must be between both roads, and how far beyond the barrels the sign is.
const PARTS_WITHIN_M: f64 = 160.0;
const GROUND_BETWEEN_M: f64 = 3.0;
const SIGN_BEYOND_M: f64 = 7.0;
/// How far apart the two roads are looked at there, in metres.
const LOOKED_AT_M: f64 = 4.0;

/// Places so far apart along a line, the way it goes at each in radians clockwise from north,
/// and which of its stretches they are on.
fn steps(line: &[Plan], every_m: f64) -> Vec<(Plan, f64, usize)> {
    let mut found = Vec::new();
    let mut left_m = 0.0;
    for (stretch, pair) in line.windows(2).enumerate() {
        let [a, b] = pair else { continue };
        let way = (b.0 - a.0, b.1 - a.1);
        let long_m = way.0.hypot(way.1);
        while left_m < long_m {
            let share = left_m / long_m;
            let at = (a.0 + way.0 * share, a.1 + way.1 * share);
            found.push((at, way.0.atan2(way.1), stretch));
            left_m += every_m;
        }
        left_m -= long_m;
    }
    found
}

/// Whether a stretch of a way is on the ground.
fn is_on_ground(way: &Way, stretch: usize) -> bool {
    !(way.bridges.iter()).any(|span| (span.first..span.last.max(span.first + 1)).contains(&stretch))
}

impl City<'_> {
    /// Puts things beside the freeways. Call once the buildings, the roads and everything else
    /// that stands about are in.
    pub fn add_freeway_things(&mut self) {
        let freeways: Vec<&Way> = (self.ways.iter())
            .filter(|way| way.kind == RoadKind::Motorway && !way.on_pier)
            .collect();
        let lines: Vec<Vec<Plan>> = freeways
            .iter()
            .map(|way| {
                way.points
                    .iter()
                    .map(|at| self.metric.metres(*at))
                    .collect()
            })
            .collect();
        let mut things: Vec<(OutdoorKind, Plan, f64)> = Vec::new();
        for (number, (way, line)) in freeways.iter().zip(&lines).enumerate() {
            let half_m = f64::from(way.width_m) * 0.5;
            if let Some((barrels, back_rad)) = self.parting(&freeways, &lines, number) {
                let (sin, cos) = back_rad.sin_cos();
                let sign = (
                    barrels.0 - sin * SIGN_BEYOND_M,
                    barrels.1 - cos * SIGN_BEYOND_M,
                );
                things.push((OutdoorKind::CrashBarrels, barrels, back_rad));
                things.push((OutdoorKind::ExitGoreSign, sign, back_rad));
            }
            for (at, way_rad, stretch) in steps(line, STEP_M) {
                let seed = seed_of(self.metric.position(at)).rotate_left(23);
                let mut drawn = chance(seed, 0);
                let kind = BESIDE.iter().find_map(|(kind, share)| {
                    drawn -= share;
                    (drawn < 0.0).then_some(*kind)
                });
                let Some(kind) = kind.filter(|_| is_on_ground(way, stretch)) else {
                    continue;
                };
                // Those on the left of a road with two ways are for whoever comes toward it.
                let is_right = way.one_way || chance(seed, 1) < 0.5;
                let side = if is_right { 1.0 } else { -1.0 };
                let heading_rad = match kind {
                    OutdoorKind::MilePost | OutdoorKind::MessageBoard if is_right => way_rad + PI,
                    OutdoorKind::MilePost | OutdoorKind::MessageBoard => way_rad,
                    _ => way_rad - side * FRAC_PI_2,
                };
                let deep_m = across_m(kind);
                let out_m = (half_m + OFF_EDGE_M + deep_m * 0.5) * side;
                let (sin, cos) = way_rad.sin_cos();
                things.push((kind, (at.0 + cos * out_m, at.1 - sin * out_m), heading_rad));
            }
        }
        for (kind, at, heading_rad) in things {
            if self.has_room_by_a_freeway(kind, at) {
                self.stand(kind, at, heading_rad);
            }
        }
    }

    /// Where a freeway has parted from another it begins on far enough for barrels to stand
    /// between, and the direction back to whoever comes, in radians clockwise from north.
    fn parting(
        &self,
        freeways: &[&Way],
        lines: &[Vec<Plan>],
        number: usize,
    ) -> Option<(Plan, f64)> {
        let (way, line) = (freeways.get(number)?, lines.get(number)?);
        let start = *line.first()?;
        let is_same = |at: &Plan| (at.0 - start.0).hypot(at.1 - start.1) < 0.5;
        // Of two that begin there, the narrower parts from the other.
        let (other, from) = lines.iter().enumerate().find_map(|(other, theirs)| {
            let from = theirs.iter().position(is_same)?;
            let wider = freeways.get(other)?.width_m > way.width_m;
            let goes_on = from + 1 < theirs.len();
            (other != number && goes_on && (wider || other < number || from > 0))
                .then_some((other, from))
        })?;
        let theirs = lines.get(other)?.get(from..)?;
        let half_m = |way: &Way| f64::from(way.width_m) * 0.5;
        let (ours_m, theirs_m) = (half_m(way), half_m(freeways.get(other)?));
        let both = steps(line, LOOKED_AT_M)
            .into_iter()
            .zip(steps(theirs, LOOKED_AT_M));
        both.take((PARTS_WITHIN_M / LOOKED_AT_M) as usize).find_map(
            |((a, a_rad, stretch), (b, b_rad, _))| {
                let apart_m = (a.0 - b.0).hypot(a.1 - b.1);
                let is_wide = apart_m > ours_m + theirs_m + GROUND_BETWEEN_M;
                let runs_along = (a_rad - b_rad).cos() > 0.5;
                (is_wide && runs_along && is_on_ground(way, stretch)).then(|| {
                    // In the middle of the ground between their edges.
                    let share = (apart_m + ours_m - theirs_m) * 0.5 / apart_m;
                    let at = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
                    (at, a_rad + PI)
                })
            },
        )
    }

    fn has_room_by_a_freeway(&self, kind: OutdoorKind, at: Plan) -> bool {
        let place = self.metric.position(at);
        let round = ((at.0, at.0), (at.1, at.1));
        let reach_m = across_m(kind) * 0.5;
        self.within(place)
            && self.in_the_way(round).is_clear(
                at,
                reach_m,
                (OFF_OTHERS_M, OFF_OTHERS_M, OFF_OTHERS_M),
            )
            && (self.taken_in(round).iter()).all(|(other, theirs_m)| {
                (other.0 - at.0).hypot(other.1 - at.1) > theirs_m + reach_m + 1.0
            })
            && !self.waters.iter().any(|water| inside(water, place))
    }
}

/// How much room a thing takes across the road it stands beside, in metres.
fn across_m(kind: OutdoorKind) -> f64 {
    let (long, deep, _) = FittingKind::Outdoor(kind).size_m();
    match kind {
        OutdoorKind::MilePost | OutdoorKind::MessageBoard | OutdoorKind::CrashBarrels => long,
        _ => deep,
    }
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::at;
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    #[test]
    fn a_freeway_has_things_beside_it_and_barrels_where_it_parts() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let road = |class: &str, line: &[(f64, f64)]| {
            let mut wkb = vec![1, 2, 0, 0, 0];
            wkb.extend((line.len() as u32).to_le_bytes());
            for (east_m, north_m) in line {
                let end = at(*east_m, *north_m);
                wkb.extend(end.0.to_le_bytes());
                wkb.extend(end.1.to_le_bytes());
            }
            let text = |value: &str| Value::Text(value.to_owned());
            vec![
                ("geometry".to_owned(), Value::Bytes(wkb)),
                ("subtype".to_owned(), text("road")),
                ("class".to_owned(), text(class)),
            ]
        };
        city.add_segments(&[
            road("motorway", &[(-900.0, 0.0), (0.0, 0.0), (900.0, 0.0)]),
            road("motorway", &[(0.0, 0.0), (150.0, -40.0), (400.0, -160.0)]),
        ]);
        city.add_freeway_things();
        let count = |kind: OutdoorKind| {
            let is = |thing: &&ow_built::Standing| thing.kind == FittingKind::Outdoor(kind);
            city.standing.iter().filter(is).count()
        };
        assert!(city.standing.len() > 12, "{}", city.standing.len());
        assert_eq!(count(OutdoorKind::CrashBarrels), 1);
        assert_eq!(count(OutdoorKind::ExitGoreSign), 1);
    }
}
