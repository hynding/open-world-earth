//! Ways that lead up onto piers.
//!
//! The map draws the road to a pier as one line, from the street above to the deck. Only what
//! is on the deck all along was laid on it, so such a road ran down to the beach and on under
//! the planks, and nobody could walk onto the pier. Here it is cut at the edge of the deck: the
//! part on it lies on the deck, and the part before it leaves the ground where the ground is as
//! high as the deck, and goes over on a bridge. The steps from a deck to the sand are given by
//! the region, because the map does not say how they go down.

use super::{City, Meeting, PIER_DECK_M, Position, SAME_POINT_M, Span, Way, meeting};
use crate::region::PierSteps;
use ow_built::RoadKind;
use std::collections::BTreeSet;

/// How close together it is looked where a way leaves a deck, and where the ground before it is
/// as high as the deck, in metres.
const LOOKED_EVERY_M: f64 = 0.5;
/// The steepest a way goes down from a deck, in metres down for each metre along.
const STEEPEST: f64 = 0.5;
/// How far beyond the edge of a deck a way that lies on it may reach, in metres: outlines are
/// not that exact.
const PAST_THE_EDGE_M: f64 = 3.0;
/// How wide steps from a deck to the sand are, in metres.
const STEPS_WIDTH_M: f32 = 2.4;

impl City<'_> {
    /// Says where steps go down from piers. Call before the roads are added.
    pub fn step_down_from_piers(&mut self, steps: &[PierSteps]) {
        self.pier_steps = steps.to_vec();
    }

    /// Whether a line on the map is on a pier rather than under it: most of it is over the deck,
    /// and it begins or ends there.
    pub(super) fn lies_on_pier(&self, line: &[Position]) -> bool {
        let halfway = self.spot_along(line, self.length_m(line) / 2.0);
        self.on_pier(halfway)
            && [line.first(), line.last()]
                .into_iter()
                .flatten()
                .any(|end| self.on_pier(*end))
    }

    /// Leads the ways that end on a deck onto it, and lays the steps the region gives.
    pub(super) fn lead_onto_piers(&mut self) {
        if self.piers.is_empty() {
            return;
        }
        let on_deck: BTreeSet<Meeting> = self
            .ways
            .iter()
            .filter(|way| way.on_pier)
            .flat_map(|way| way.points.iter().map(|at| meeting(*at)))
            .collect();
        let mut led = Vec::with_capacity(self.ways.len());
        for way in std::mem::take(&mut self.ways) {
            match self.led_onto_deck(&way, &on_deck) {
                Some(parts) => led.extend(parts),
                None => led.push(way),
            }
        }
        self.ways = led;
        for PierSteps { top, foot } in std::mem::take(&mut self.pier_steps) {
            let steps = Way {
                kind: RoadKind::Path,
                width_m: STEPS_WIDTH_M,
                points: vec![foot, top],
                name: None,
                on_pier: false,
                one_way: false,
                bridges: Vec::new(),
                round: None,
                trains: ow_built::Trains::default(),
                steps: false,
            };
            let on_deck = BTreeSet::from([meeting(top)]);
            if let Some(parts) = self.led_onto_deck(&steps, &on_deck) {
                self.ways.extend(parts);
            }
        }
    }

    /// The part of a way before a deck and the part on it, for one that goes from the ground to
    /// a place on a deck where another goes on.
    fn led_onto_deck(&self, way: &Way, on_deck: &BTreeSet<Meeting>) -> Option<[Way; 2]> {
        let is_plain = way.bridges.is_empty() && way.kind != RoadKind::Rail;
        let (first, last) = (*way.points.first()?, *way.points.last()?);
        if !is_plain || self.on_pier(first) == self.on_pier(last) {
            return None;
        }
        let begins_on_deck = self.on_pier(first);
        let deck_end = if begins_on_deck { first } else { last };
        if !way.on_pier && !on_deck.contains(&meeting(deck_end)) {
            return None;
        }
        // From the ground to the deck, whichever way it was drawn.
        let mut way = way.clone();
        if begins_on_deck {
            way.turn_round();
        }
        let long_m = self.length_m(&way.points);
        let steps = (long_m / LOOKED_EVERY_M).ceil() as usize;
        // Back from the deck to its edge, and on to ground that is as high.
        let mut looked = (0..=steps).map(|step| (long_m - step as f64 * LOOKED_EVERY_M).max(0.0));
        let edge_m =
            looked.find(|along_m| !self.on_pier(self.spot_along(&way.points, *along_m)))?;
        if way.on_pier && edge_m < PAST_THE_EDGE_M {
            return None;
        }
        let high_m = looked
            .find(|along_m| self.ground_m(self.spot_along(&way.points, *along_m)) >= PIER_DECK_M);
        let from_m = high_m.unwrap_or(0.0);
        let drop_m = f64::from(PIER_DECK_M - self.ground_m(self.spot_along(&way.points, from_m)));
        if drop_m > (edge_m - from_m) * STEEPEST {
            return None;
        }
        let leaves = self.point_at(&mut way.points, from_m);
        let edge = self.point_at(&mut way.points, edge_m);
        if leaves >= edge || edge + 1 >= way.points.len() {
            return None;
        }
        let mut on_it = Way {
            points: way.points.get(edge..)?.to_vec(),
            on_pier: true,
            ..way.clone()
        };
        way.on_pier = false;
        way.points.truncate(edge + 1);
        way.bridges = vec![Span {
            first: leaves,
            last: edge,
            from_m: 0.0,
            to_m: 0.0,
            level: 1,
        }];
        if begins_on_deck {
            way.turn_round();
            on_it.turn_round();
        }
        Some([way, on_it])
    }

    /// The place so far along a line, in metres.
    fn spot_along(&self, line: &[Position], along_m: f64) -> Position {
        let mut gone_m = 0.0;
        for pair in line.windows(2) {
            let &[a, b] = pair else { continue };
            let step_m = self.metric.distance_m(a, b);
            if along_m <= gone_m + step_m && step_m > SAME_POINT_M {
                let t = (along_m - gone_m) / step_m;
                return (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            }
            gone_m += step_m;
        }
        line.last().copied().unwrap_or((0.0, 0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::segment_at;
    use super::super::{LaidPoint, METRES_PER_DEGREE};
    use super::*;
    use crate::sources::overture::Row;
    use crate::sources::sentinel2::Mosaic;
    use crate::sources::usgs::Heights;
    use ow_geo::GeoRect;

    /// A shore that comes down from 20 m to 2 m over 100 m from east to west.
    #[derive(Debug)]
    struct Slope;

    fn east_m(longitude_deg: f64) -> f64 {
        (longitude_deg + 118.5) * METRES_PER_DEGREE * 34.05_f64.to_radians().cos()
    }

    impl Heights for Slope {
        fn sample(&self, _: f64, longitude_deg: f64) -> Option<f32> {
            Some((2.0 + 0.18 * east_m(longitude_deg)).clamp(2.0, 20.0) as f32)
        }
    }

    fn at(east_m: f64, north_m: f64) -> Position {
        let degree_m = METRES_PER_DEGREE * 34.05_f64.to_radians().cos();
        (
            -118.5 + east_m / degree_m,
            34.05 + north_m / METRES_PER_DEGREE,
        )
    }

    fn laid(roads: &[Row], steps: &[PierSteps]) -> Vec<Vec<LaidPoint>> {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Slope, &scene);
        city.piers = vec![vec![
            at(10.0, -10.0),
            at(10.0, 10.0),
            at(-90.0, 10.0),
            at(-90.0, -10.0),
        ]];
        city.step_down_from_piers(steps);
        city.add_segments(roads);
        city.ways.iter().map(|way| city.laid(way, 0.0)).collect()
    }

    fn highest_and_lowest(points: &[LaidPoint], from_m: f64, to_m: f64) -> (f32, f32) {
        points
            .iter()
            .filter(|point| (from_m..to_m).contains(&east_m(point.at.0)))
            .fold((f32::MIN, f32::MAX), |(high, low), point| {
                (high.max(point.height_m), low.min(point.height_m))
            })
    }

    #[test]
    fn the_road_to_a_pier_comes_down_as_far_as_its_deck_and_goes_on_there() {
        let on_it = segment_at(&[at(-20.0, 0.0), at(-80.0, 0.0)]);
        for line in [
            [at(120.0, 0.0), at(-20.0, 0.0)],
            [at(-20.0, 0.0), at(120.0, 0.0)],
        ] {
            let ways = laid(&[segment_at(&line), on_it.clone()], &[]);
            let all: Vec<LaidPoint> = ways.concat();
            let (high, low) = highest_and_lowest(&all, -90.0, 20.0);
            assert!(
                high <= PIER_DECK_M + 0.1 && low >= PIER_DECK_M - 0.1,
                "{high} {low}"
            );
            assert!(highest_and_lowest(&all, 95.0, 121.0).0 > 19.0);
        }
    }

    #[test]
    fn a_path_under_a_pier_stays_under_it() {
        let on_it = segment_at(&[at(-20.0, 0.0), at(-80.0, 0.0)]);
        let across = segment_at(&[at(-50.0, 40.0), at(-50.0, -40.0)]);
        let under = segment_at(&[at(60.0, 5.0), at(-15.0, 5.0)]);
        let ways = laid(&[across, under, on_it], &[]);
        let lowest = |points: &[LaidPoint]| points.iter().map(|p| p.height_m).fold(9.0, f32::min);
        assert!(lowest(&ways[1]) < 3.0);
        assert!(ways.iter().any(|way| lowest(way) >= PIER_DECK_M));
    }

    #[test]
    fn steps_go_down_from_a_deck_to_the_sand() {
        let steps = PierSteps {
            top: at(-50.0, 5.0),
            foot: at(-50.0, 24.0),
        };
        let ways = laid(&[], &[steps]);
        assert_eq!(ways.len(), 2);
        let heights: Vec<f32> = ways[0].iter().map(|point| point.height_m).collect();
        assert!((heights[0] - 2.0).abs() < 0.1, "{heights:?}");
        assert!((heights[heights.len() - 1] - PIER_DECK_M).abs() < 0.1);
        assert!(heights.windows(2).all(|pair| pair[1] >= pair[0]));
        // Too steep ones are not laid.
        let steep = PierSteps {
            foot: at(-50.0, 13.0),
            ..steps
        };
        assert!(laid(&[], &[steep]).is_empty());
    }
}
