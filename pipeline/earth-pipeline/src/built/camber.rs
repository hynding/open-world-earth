//! How roads slope from side to side: from their middle down to both gutters, so that rain runs
//! off, and in bends down to the inside, so that they are easier to hold.
//!
//! The source says nothing of either, and its heights are too far apart to show it. A street is
//! given the slope that streets are built with. Where others meet it, and where tracks cross it,
//! it comes to be level, as real ones do.

use super::{City, LaidPoint, Way};
use ow_built::{RoadKind, RoadPoint};
use std::collections::HashMap;

/// How much a street falls from its middle to its gutters, in metres down for each metre, and
/// how much higher its middle is than those at most, in metres.
const FALLS: f32 = 0.02;
const RISES_MOST_M: f32 = 0.1;
/// Less than this is not worth telling.
const FALLS_LEAST: f32 = 0.002;
/// How far from where others meet it a street is level, and how far on it takes to have all of
/// its slope, in metres.
const LEVEL_WITHIN_M: f64 = 7.0;
const EASES_IN_M: f64 = 12.0;
/// How far apart the places along tracks are noted, in metres.
const TRACK_EVERY_M: f64 = 5.0;
/// Streets that lean this much to one side fall all that way.
const LEANS_ALL: f32 = 0.02;
/// How far before and behind a place the bend there is measured, in metres.
const BEND_OVER_M: f64 = 22.0;
/// The share of what pulls outward in a bend at the usual speed that its tilt makes up for, the
/// most a road is tilted, and the least that is worth it, as metres up for each metre across.
const TILTS_FOR: f64 = 0.35;
const TILTS_MOST: f64 = 0.06;
const TILTS_LEAST: f64 = 0.012;
/// Bends with a smaller radius than this are corners, in metres.
const CORNER_BELOW_M: f64 = 22.0;
/// How far from where others meet it a road is not tilted, and how far on it takes to have all
/// of its tilt, in metres.
const NO_TILT_WITHIN_M: f64 = 12.0;
const TILTS_IN_M: f64 = 25.0;
const GRAVITY_M_S2: f64 = 9.81;
/// The size of the cells that places are looked up in, in metres: no less than the farthest one
/// is looked for.
const CELL_M: f64 = 40.0;

/// A place on the plan of the region, in metres.
type Plan = (f64, f64);

/// Where roads have to be level.
#[derive(Debug, Default)]
pub(super) struct Meetings {
    cells: HashMap<(i64, i64), Vec<Plan>>,
}

fn cell_of(at: Plan) -> (i64, i64) {
    (
        (at.0 / CELL_M).floor() as i64,
        (at.1 / CELL_M).floor() as i64,
    )
}

impl Meetings {
    fn put(&mut self, at: Plan) {
        self.cells.entry(cell_of(at)).or_default().push(at);
    }

    /// How far the nearest is, in metres, if it is no farther than a cell is long.
    fn away_m(&self, at: Plan) -> f64 {
        let (x, y) = cell_of(at);
        (y - 1..=y + 1)
            .flat_map(|y| (x - 1..=x + 1).map(move |x| (x, y)))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .map(|other| (other.0 - at.0).hypot(other.1 - at.1))
            .fold(f64::MAX, f64::min)
    }
}

/// How far something has come from 0 to 1 at `at` between two values, evenly at both ends.
fn eased(at: f64, from: f64, takes: f64) -> f64 {
    let share = ((at - from) / takes).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// How fast roads of a kind that are tilted in bends are driven, in metres per second.
fn driven_m_s(kind: RoadKind) -> Option<f64> {
    match kind {
        RoadKind::Motorway => Some(27.0),
        RoadKind::Major => Some(16.0),
        RoadKind::Minor => Some(13.0),
        _ => None,
    }
}

impl City<'_> {
    /// Notes where streets meet and tracks run. Call when every road is there.
    pub(super) fn find_meetings(&mut self) {
        /// How many roads end at a place, and how many go on through it.
        type Met = (Plan, u32, u32);
        let mut met: HashMap<(i64, i64), Met> = HashMap::new();
        let mut meetings = Meetings::default();
        for way in &self.ways {
            let line: Vec<Plan> = way
                .points
                .iter()
                .map(|at| self.metric.metres(*at))
                .collect();
            match way.kind {
                RoadKind::Rail => {
                    for pair in line.windows(2) {
                        let [a, b] = pair else { continue };
                        let by = (b.0 - a.0, b.1 - a.1);
                        let pieces = (by.0.hypot(by.1) / TRACK_EVERY_M).ceil().max(1.0) as u32;
                        for piece in 0..=pieces {
                            let share = f64::from(piece) / f64::from(pieces);
                            meetings.put((a.0 + by.0 * share, a.1 + by.1 * share));
                        }
                    }
                }
                RoadKind::Path | RoadKind::Service | RoadKind::Runway => {}
                _ => {
                    let last = line.len().saturating_sub(1);
                    for (index, (at, place)) in line.iter().zip(&way.points).enumerate() {
                        let part = |degrees: f64| (degrees * 1.0e7).round() as i64;
                        let key = (part(place.0), part(place.1));
                        let entry = met.entry(key).or_insert((*at, 0, 0));
                        if index == 0 || index == last {
                            entry.1 += 1;
                        } else {
                            entry.2 += 1;
                        }
                    }
                }
            }
        }
        for (at, ends, through) in met.into_values() {
            if ends + 2 * through >= 3 {
                meetings.put(at);
            }
        }
        self.meetings = meetings;
    }

    /// How much a street falls to its gutters at each point of a piece of it, where it leans as
    /// `leans` says: metres down for each metre from its middle, or nothing where it does not.
    pub(super) fn crowns(&self, way: &Way, points: &[RoadPoint], leans: &[f32]) -> Vec<f32> {
        let has_one = matches!(
            way.kind,
            RoadKind::Major | RoadKind::Minor | RoadKind::Residential
        ) && way.round.is_none();
        if !has_one || way.width_m <= 0.0 {
            return Vec::new();
        }
        let most = FALLS.min(RISES_MOST_M / (way.width_m * 0.5));
        let crowns: Vec<f32> = points
            .iter()
            .enumerate()
            .map(|(index, laid)| {
                let place = (laid.point.longitude_deg, laid.point.latitude_deg);
                let away_m = self.meetings.away_m(self.metric.metres(place));
                let lean = leans.get(index).copied().unwrap_or(0.0).abs();
                let level = (1.0 - lean / LEANS_ALL).max(0.0);
                most * eased(away_m, LEVEL_WITHIN_M, EASES_IN_M) as f32 * level
            })
            .collect();
        if crowns.iter().all(|falls| *falls < FALLS_LEAST) {
            return Vec::new();
        }
        crowns
    }

    /// How much a road is tilted in its bends at each point it is laid through: metres up to its
    /// left for each metre across.
    pub(super) fn tilts(&self, way: &Way, laid: &[LaidPoint]) -> Vec<f64> {
        let level = vec![0.0; laid.len()];
        let Some(speed_m_s) = driven_m_s(way.kind).filter(|_| way.round.is_none()) else {
            return level;
        };
        let line: Vec<Plan> = laid
            .iter()
            .map(|laid| self.metric.metres(laid.at))
            .collect();
        let mut alongs = Vec::with_capacity(line.len());
        let mut long_m = 0.0;
        for (index, at) in line.iter().enumerate() {
            if let Some(before) = index.checked_sub(1).and_then(|before| line.get(before)) {
                long_m += (at.0 - before.0).hypot(at.1 - before.1);
            }
            alongs.push(long_m);
        }
        let place_at = |along_m: f64| -> Option<Plan> {
            let next = alongs
                .partition_point(|m| *m < along_m)
                .clamp(1, line.len() - 1);
            let (from_m, to_m) = (alongs.get(next - 1)?, alongs.get(next)?);
            let (a, b) = (line.get(next - 1)?, line.get(next)?);
            let share = ((along_m - from_m) / (to_m - from_m).max(1e-6)).clamp(0.0, 1.0);
            Some((a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share))
        };
        if line.len() < 2 || long_m < BEND_OVER_M {
            return level;
        }
        // To the left is more than 0.
        let bend = |along_m: f64| -> Option<f64> {
            let at = place_at(along_m)?;
            let (before_m, after_m) = (BEND_OVER_M.min(along_m), BEND_OVER_M.min(long_m - along_m));
            if before_m < 1.0 || after_m < 1.0 {
                return Some(0.0);
            }
            let (from, to) = (place_at(along_m - before_m)?, place_at(along_m + after_m)?);
            let (into, out) = ((at.0 - from.0, at.1 - from.1), (to.0 - at.0, to.1 - at.1));
            let cross = into.0 * out.1 - into.1 * out.0;
            let turned = cross.atan2(into.0 * out.0 + into.1 * out.1);
            Some(turned / ((before_m + after_m) * 0.5))
        };
        let wanted = |along_m: f64| {
            let per_m = bend(along_m).unwrap_or(0.0);
            if per_m.abs() > 1.0 / CORNER_BELOW_M {
                return 0.0;
            }
            let tilt = TILTS_FOR * speed_m_s * speed_m_s * per_m / GRAVITY_M_S2;
            // The outside is the higher side.
            -tilt.clamp(-TILTS_MOST, TILTS_MOST)
        };
        line.iter()
            .zip(&alongs)
            .map(|(at, along_m)| {
                // Evened out over the length a bend is measured on.
                let around = [-1.0, -0.5, 0.0, 0.5, 1.0]
                    .map(|share| wanted((along_m + share * BEND_OVER_M).clamp(0.0, long_m)));
                let tilt = around.iter().sum::<f64>() / around.len() as f64;
                if tilt.abs() < TILTS_LEAST {
                    return 0.0;
                }
                tilt * eased(self.meetings.away_m(*at), NO_TILT_WITHIN_M, TILTS_IN_M)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::built::point;
    use crate::sources::sentinel2::Mosaic;
    use ow_geo::GeoRect;

    /// Level ground 40 m up.
    struct Level;

    impl super::super::Heights for Level {
        fn sample(&self, _: f64, _: f64) -> Option<f32> {
            Some(40.0)
        }
    }

    fn with_city(lines: &[&[Plan]], kind: RoadKind, look: impl FnOnce(&City<'_>)) {
        let bounds = GeoRect::from_degrees(-118.52, 34.02, -118.47, 34.07);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Level, &scene);
        for line in lines {
            let points = line.iter().map(|at| city.metric.position(*at)).collect();
            city.ways.push(Way {
                round: None,
                kind,
                width_m: 9.0,
                points,
                name: None,
                on_pier: false,
                trains: ow_built::Trains::None,
                one_way: false,
                bridges: Vec::new(),
                steps: false,
            });
        }
        city.find_meetings();
        look(&city);
    }

    #[test]
    fn a_street_falls_to_its_gutters_but_not_where_another_meets_it() {
        let main: &[Plan] = &[(-100.0, 0.0), (0.0, 0.0), (100.0, 0.0)];
        with_city(
            &[main, &[(0.0, 0.0), (0.0, 80.0)]],
            RoadKind::Minor,
            |city| {
                let points: Vec<RoadPoint> = city
                    .laid(&city.ways[0], 0.0)
                    .iter()
                    .map(|laid| RoadPoint {
                        point: point(laid.at),
                        height_m: laid.height_m,
                    })
                    .collect();
                let crowns = city.crowns(&city.ways[0], &points, &[]);
                assert_eq!(crowns.len(), points.len());
                assert!((crowns[0] - FALLS).abs() < 1e-6, "{crowns:?}");
                assert!(crowns.contains(&0.0), "{crowns:?}");
                // One that leans falls all to one side.
                let leans = vec![0.05; points.len()];
                assert!(city.crowns(&city.ways[0], &points, &leans).is_empty());
            },
        );
    }

    #[test]
    fn a_road_is_tilted_down_to_the_inside_of_a_bend_and_not_where_it_is_straight() {
        // A hundred metres straight on, then round to the left.
        let mut line: Vec<Plan> = vec![(0.0, 0.0), (100.0, 0.0)];
        line.extend((1..=16).map(|step| {
            let (sin, cos) = (f64::from(step) * 0.08).sin_cos();
            (100.0 + 150.0 * sin, 150.0 * (1.0 - cos))
        }));
        with_city(&[&line], RoadKind::Major, |city| {
            let laid = city.laid(&city.ways[0], 0.0);
            let tilts = city.tilts(&city.ways[0], &laid);
            assert_eq!(tilts.len(), laid.len());
            assert_eq!(tilts[2], 0.0);
            // Higher on the right, which is the outside.
            let middle = tilts[tilts.len() * 2 / 3];
            assert!((-TILTS_MOST..-0.04).contains(&middle), "{tilts:?}");
        });
        with_city(&[&line], RoadKind::Residential, |city| {
            let laid = city.laid(&city.ways[0], 0.0);
            assert!(
                city.tilts(&city.ways[0], &laid)
                    .iter()
                    .all(|tilt| *tilt == 0.0)
            );
        });
    }
}
