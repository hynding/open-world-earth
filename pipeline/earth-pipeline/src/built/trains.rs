//! The railways that trains run on, and the gates where streets cross them.
//!
//! The map gives a railway no more than a name, and draws those that are
//! only planned and those under the ground as it does the rest. What runs on
//! which is said by name in the region file. A track without a name between
//! two parts of a line is part of it, and so is one where trains stop.

use super::{City, Position, Way, crossing, point};
use crate::region::RailRule;
use ow_built::{FittingKind, RoadKind, Standing, Trains};
use ow_geo::GeoRect;

/// How far before the nearest track a gate stands, measured straight away from the track, in
/// metres.
const GATE_BEFORE_M: f64 = 4.6;
/// How far beside the edge of the road it stands, in metres.
const GATE_BESIDE_M: f64 = 0.9;
/// The farthest back along a road that a gate is put where the two cross at a sharp angle, in
/// metres.
const GATE_MOST_M: f64 = 14.0;
/// Tracks no farther apart along a road than this are crossed at once, in metres.
const SAME_CROSSING_M: f64 = 32.0;
/// How much higher or lower than a track a road is that does not cross it there, in metres.
const LEVEL_WITHIN_M: f64 = 2.0;

/// Where a road crosses a track: how far along the road, and how far along it a gate stands from
/// there, in metres.
type Crossed = (f64, f64);

impl City<'_> {
    /// Has trains run on the railways as a region says. Call before the roads are added.
    pub fn run_on(&mut self, rails: &[RailRule]) {
        self.rails = rails.to_vec();
    }

    /// Which trains run on a road or railway with a name. `None` for a railway that is not
    /// there.
    pub(super) fn trains_on(&self, kind: RoadKind, name: Option<&str>) -> Option<Trains> {
        if kind != RoadKind::Rail {
            return Some(Trains::None);
        }
        self.rails
            .iter()
            .filter(|rule| rule.within.is_none())
            .find(|rule| name.is_some_and(|name| name.contains(rule.named.as_str())))
            .map_or(Some(Trains::None), |rule| rule.trains)
    }

    /// The parts of a line of track that are not under the ground.
    pub(super) fn above_ground(
        &self,
        line: Vec<Position>,
        name: Option<&str>,
    ) -> Vec<Vec<Position>> {
        let under: Vec<&GeoRect> = (self.rails.iter())
            .filter(|rule| name.is_some_and(|name| name.contains(rule.named.as_str())))
            .filter_map(|rule| rule.within.as_ref())
            .collect();
        if under.is_empty() {
            return vec![line];
        }
        let is_under = |at: &Position| {
            let (north, east) = (at.1.to_radians(), at.0.to_radians());
            under.iter().any(|area| area.contains(north, east))
        };
        line.split(is_under)
            .filter(|part| part.len() > 1)
            .map(<[Position]>::to_vec)
            .collect()
    }

    /// Has trains run where a line goes on without its name, and where they stop.
    pub(super) fn run_trains(&mut self) {
        let mut runs: Vec<(usize, Trains)> = Vec::new();
        for line in self.straight_lines() {
            let of = |track: usize| self.ways.get(track).map_or(Trains::None, |way| way.trains);
            let named: Vec<(usize, Trains)> = line
                .iter()
                .enumerate()
                .map(|(place, (track, _))| (place, of(*track)))
                .filter(|(_, trains)| *trains != Trains::None)
                .collect();
            for pair in named.windows(2) {
                let &[(from, before), (to, after)] = pair else {
                    continue;
                };
                let trains = match (before, after) {
                    (Trains::Passengers, Trains::Passengers) => Trains::Passengers,
                    _ => Trains::Freight,
                };
                let between = line.get(from + 1..to).unwrap_or_default();
                runs.extend(between.iter().map(|(track, _)| (*track, trains)));
            }
        }
        for (track, way) in self.ways.iter().enumerate() {
            if way.kind == RoadKind::Rail && self.has_train_stop(way) {
                runs.push((track, Trains::Passengers));
            }
        }
        for (track, trains) in runs {
            // The tracks of trams are theirs alone.
            if let Some(way) = self.ways.get_mut(track).filter(|way| !way.one_way) {
                way.trains = trains;
            }
        }
    }

    /// Puts gates before the railways that streets cross on the ground, one for each way that
    /// cars come, once the roads are in.
    pub fn add_crossing_gates(&mut self) {
        let tracks: Vec<&Way> = self
            .ways
            .iter()
            .filter(|way| way.kind == RoadKind::Rail && way.trains != Trains::None)
            .collect();
        let near = self.roads_near(&tracks);
        let mut crossed: std::collections::BTreeMap<usize, Vec<Crossed>> =
            std::collections::BTreeMap::new();
        for track in &tracks {
            for (number, rail) in track.points.windows(2).enumerate() {
                let &[c, d] = rail else { continue };
                if track.is_bridge(number) {
                    continue;
                }
                let line = (self.metric.metres(c), self.metric.metres(d));
                let roads: std::collections::BTreeSet<(usize, usize)> = super::cells(rail)
                    .filter_map(|cell| near.get(&cell))
                    .flatten()
                    .copied()
                    .collect();
                for (index, stretch) in roads {
                    let Some(road) = self.ways.get(index).filter(|road| has_gates(road.kind))
                    else {
                        continue;
                    };
                    let Some(&[a, b]) = road.points.get(stretch..stretch + 2) else {
                        continue;
                    };
                    let across = (self.metric.metres(a), self.metric.metres(b));
                    let Some((_, share)) = crossing(line, across) else {
                        continue;
                    };
                    let at = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
                    let road_m = f64::from(self.beside_m(road.width_m, a, b, at));
                    if (road_m - f64::from(self.ground_m(at))).abs() > LEVEL_WITHIN_M {
                        continue;
                    }
                    let along_m = self.alongs(road).get(stretch).copied().unwrap_or(0.0)
                        + self.metric.distance_m(a, b) * share;
                    let sine = sine_between(line, across).max(1e-3);
                    let back_m = (GATE_BEFORE_M / sine).min(GATE_MOST_M);
                    crossed.entry(index).or_default().push((along_m, back_m));
                }
            }
        }
        let mut gates = Vec::new();
        for (index, mut places) in crossed {
            let Some(road) = self.ways.get(index) else {
                continue;
            };
            places.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut spans: Vec<(f64, f64)> = Vec::new();
            for (along_m, back_m) in places {
                match spans.last_mut() {
                    Some(last) if along_m - last.1 < SAME_CROSSING_M => {
                        last.1 = along_m + back_m;
                    }
                    _ => spans.push((along_m - back_m, along_m + back_m)),
                }
            }
            for (from_m, to_m) in spans {
                gates.extend(self.gate(road, from_m, 1.0));
                if !road.one_way {
                    gates.extend(self.gate(road, to_m, -1.0));
                }
            }
        }
        self.summary.crossing_gates += gates.len();
        self.standing.extend(gates);
    }

    /// A gate to the right of a road so far along it for whoever goes the way its points run,
    /// or with `way` less than nothing the other way. `None` off the end of the road.
    fn gate(&self, road: &Way, along_m: f64, way: f64) -> Option<Standing> {
        let alongs = self.alongs(road);
        let (at, toward) = self.place_along(&road.points, &alongs, along_m)?;
        let long = toward.0.hypot(toward.1).max(1e-9);
        let aside_m = (f64::from(road.width_m) * 0.5 + GATE_BESIDE_M) * way;
        let at = (
            at.0 + toward.1 / long * aside_m,
            at.1 - toward.0 / long * aside_m,
        );
        let at: Position = self.metric.position(at);
        self.within(at).then(|| Standing {
            kind: FittingKind::CrossingGate,
            point: point(at),
            base_m: self.ground_m(at),
            heading_rad: None,
        })
    }
}

/// Whether a road that crosses a railway has gates there. Ways into yards have only signs.
fn has_gates(kind: RoadKind) -> bool {
    matches!(
        kind,
        RoadKind::Major | RoadKind::Minor | RoadKind::Residential
    )
}

/// The sine of the angle between two lines on the plan.
fn sine_between(one: (super::Plan, super::Plan), other: (super::Plan, super::Plan)) -> f64 {
    let way = |(a, b): (super::Plan, super::Plan)| (b.0 - a.0, b.1 - a.1);
    let (a, b) = (way(one), way(other));
    let long = a.0.hypot(a.1) * b.0.hypot(b.1);
    ((a.0 * b.1 - a.1 * b.0) / long.max(1e-9)).abs()
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::helipads::tests::at;
    use super::*;
    use crate::built::tests::{Cutting, segment_at};
    use crate::built::{Row, column};
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;

    pub(in crate::built) fn track(name: Option<&str>, points: &[Position]) -> Row {
        let mut row = segment_at(points);
        row.retain(|(column, _)| column != "names");
        for (name, value) in &mut row {
            match name.as_str() {
                "subtype" => *value = Value::Text("rail".to_owned()),
                "class" => *value = Value::Null,
                _ => {}
            }
        }
        if let Some(name) = name {
            let names = vec![("primary".to_owned(), Value::Text(name.to_owned()))];
            row.push(("names".to_owned(), Value::Record(names)));
        }
        assert!(column(&row, "geometry").is_some());
        row
    }

    pub(in crate::built) fn rules() -> Vec<RailRule> {
        let rule = |named: &str, trains: Option<Trains>| RailRule {
            named: named.to_owned(),
            trains,
            within: None,
        };
        vec![
            rule("Line of 2030", None),
            rule("Coast", Some(Trains::Passengers)),
        ]
    }

    #[test]
    fn a_track_is_left_out_where_it_is_under_the_ground() {
        let scene = Mosaic::new(Vec::new());
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let mut city = City::new(bounds, &Cutting, &scene);
        city.run_on(&[RailRule {
            named: "Line A".to_owned(),
            trains: None,
            within: Some(GeoRect::from_degrees(-118.505, 34.04, -118.495, 34.06)),
        }]);
        let places = [-118.515, -118.51, -118.5, -118.49, -118.485];
        let points: Vec<Position> = places.map(|east| (east, 34.05)).to_vec();
        city.add_segments(&[track(Some("Line A"), &points)]);
        let long: Vec<usize> = city.ways.iter().map(|way| way.points.len()).collect();
        assert_eq!(long, [2, 2]);
    }

    #[test]
    fn a_line_goes_on_where_it_has_no_name_and_a_planned_one_is_left_out() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.run_on(&rules());
        city.add_segments(&[
            track(Some("Coast Line"), &[at(-300.0, 0.0), at(-100.0, 0.0)]),
            track(None, &[at(-100.0, 0.0), at(100.0, 0.0)]),
            track(Some("Coast Line"), &[at(100.0, 0.0), at(300.0, 0.0)]),
            track(None, &[at(-100.0, 0.0), at(0.0, 30.0)]),
            track(Some("Line of 2030"), &[at(-300.0, 90.0), at(300.0, 90.0)]),
        ]);
        let run: Vec<Trains> = city.ways.iter().map(|way| way.trains).collect();
        assert_eq!(run.len(), 4, "{run:?}");
        let count = |trains| run.iter().filter(|run| **run == trains).count();
        assert_eq!((count(Trains::Passengers), count(Trains::None)), (3, 1));
    }

    #[test]
    fn a_street_has_a_gate_on_the_right_on_each_side_of_two_tracks() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.run_on(&rules());
        // North over two tracks 5 m apart, well away from the cutting.
        city.add_segments(&[
            segment_at(&[at(-300.0, -80.0), at(-300.0, 80.0)]),
            track(Some("Coast Line"), &[at(-400.0, 0.0), at(-200.0, 0.0)]),
            track(Some("Coast Line"), &[at(-400.0, 5.0), at(-200.0, 5.0)]),
        ]);
        city.add_crossing_gates();
        let from = city.metric.metres(at(0.0, 0.0));
        let gates: Vec<(f64, f64)> = city
            .standing
            .iter()
            .map(|gate| {
                let at = (gate.point.longitude_deg, gate.point.latitude_deg);
                let at = city.metric.metres(at);
                (at.0 - from.0 + 300.0, at.1 - from.1)
            })
            .collect();
        assert_eq!(gates.len(), 2, "{gates:?}");
        assert!(gates[0].0 > 3.0 && gates[0].1 < -4.0, "{gates:?}");
        assert!(gates[1].0 < -3.0 && gates[1].1 > 9.0, "{gates:?}");
    }
}
