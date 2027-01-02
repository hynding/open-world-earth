//! Railways carried level over what lies under them.
//!
//! The survey is of the bare ground, so a street in an underpass or a river has its own height
//! where a railway goes over it, and the map does not always say that the track is on a bridge
//! there. No train climbs as steeply as the side of an underpass. So wherever a line of trains
//! would go down and up again more steeply than a railway can, it is on a bridge between the two
//! sides.
//!
//! In other places the survey has the bank of a road across a railway that goes under it, or has
//! left out the bank that the railway is on. There the track gets a ramp.

use super::{City, Meeting, RoadKind, Span, Way, meeting};
use ow_built::Trains;
use std::collections::{BTreeMap, BTreeSet};

/// The steepest that a line of trains goes down only to climb again, as a share of its length.
const DIP_STEEPEST: f64 = 0.03;
/// The steepest that it goes from one height to another, as a share of its length. This is more
/// than a real one has, so that no ramp is longer than it must be.
const RAMP_STEEPEST: f64 = 0.05;
/// How deep a dip is at least for the track to go over it on a bridge, in metres.
const DIP_LEAST_M: f64 = 1.0;
/// How far under a track that is level the ground may be before it is on the ground again, in
/// metres.
const ON_GROUND_M: f64 = 0.2;
/// How far apart the heights of a track are looked at, in metres.
const LOOKED_AT_EVERY_M: f64 = 10.0;
/// How often heights are carried from one track to the next that it meets. A dip may lie under
/// this many tracks in a row.
const CARRIED_ON: usize = 12;
/// A track as it lies and as it is made level.
struct Lie {
    /// The number of the way.
    way: usize,
    /// How far along the way each place is that is looked at, in metres.
    along_m: Vec<f64>,
    /// The height of the track there, in metres.
    lies_m: Vec<f64>,
    /// How high it is there for a train that has come from the first point, going down no more
    /// steeply than it can, in metres.
    forward_m: Vec<f64>,
    /// The same for one from the last point.
    back_m: Vec<f64>,
    /// How high the track has to be there, in metres.
    level_m: Vec<f64>,
    /// The points of the way, where others may meet it, each with the number of its place.
    points: Vec<(usize, Meeting)>,
}

impl Lie {
    /// Carries the heights along from both ends, getting lower by a share of the way. `from_m`
    /// has how high the tracks are that come in at each place, in metres.
    fn carry(&mut self, from_m: &[f64], steepest: f64) {
        let places = self.lies_m.iter().zip(&self.along_m).zip(from_m);
        let mut before = (f64::NEG_INFINITY, 0.0);
        for (((lies_m, along_m), from_m), forward_m) in places.clone().zip(&mut self.forward_m) {
            let carried_m = before.0 - (along_m - before.1) * steepest;
            *forward_m = carried_m.max(*lies_m).max(*from_m);
            before = (*forward_m, *along_m);
        }
        let mut after = (f64::NEG_INFINITY, 0.0);
        for (((lies_m, along_m), from_m), back_m) in places.zip(&mut self.back_m).rev() {
            let carried_m = after.0 - (after.1 - along_m) * steepest;
            *back_m = carried_m.max(*lies_m).max(*from_m);
            after = (*back_m, *along_m);
        }
    }

    /// How high the track has to be at a place by what was carried along: as high as from either
    /// end for a dip, and as from the higher one for a ramp.
    fn wanted_m(&self, index: usize, is_ramp: bool) -> f64 {
        let at = |heights: &[f64]| heights.get(index).copied().unwrap_or(0.0);
        let (forward_m, back_m) = (at(&self.forward_m), at(&self.back_m));
        if is_ramp {
            forward_m.max(back_m)
        } else {
            forward_m.min(back_m)
        }
    }

    /// Takes in what was carried along, and begins again.
    fn take_in(&mut self, is_ramp: bool) {
        for index in 0..self.level_m.len() {
            let wanted_m = self.wanted_m(index, is_ramp);
            if let Some(level_m) = self.level_m.get_mut(index) {
                *level_m = level_m.max(wanted_m);
            }
        }
        self.forward_m.clone_from(&self.lies_m);
        self.back_m.clone_from(&self.lies_m);
    }
}

impl City<'_> {
    /// Has the railways of trains go over the dips in the ground under them on bridges. Call
    /// before the bridges are given their heights. A place where no trains run stays as it is.
    pub(super) fn bridge_dips(&mut self) {
        if self.ways.iter().all(|way| way.trains == Trains::None) {
            return;
        }
        let mut lies: Vec<Lie> = self
            .on_train_lines()
            .into_iter()
            .filter_map(|index| self.lie_of(index, self.ways.get(index)?))
            .collect();
        for (steepest, is_ramp) in [(DIP_STEEPEST, false), (RAMP_STEEPEST, true)] {
            for _ in 0..CARRIED_ON {
                carry_on(&mut lies, steepest, is_ramp);
            }
            for lie in &mut lies {
                lie.take_in(is_ramp);
            }
        }
        for lie in &lies {
            let dips = dips_of(lie);
            let Some(way) = self.ways.get(lie.way).filter(|_| !dips.is_empty()) else {
                continue;
            };
            // With the bridges it has, as far as they reach beyond the dips.
            let alongs = self.alongs(way);
            let along = |index: usize| alongs.get(index).copied().unwrap_or(0.0);
            let known = way
                .bridges
                .iter()
                .map(|span| (along(span.first), along(span.last)));
            let decks = super::apart(known.chain(dips).collect());
            let mut points = way.points.clone();
            let mut bridges: Vec<Span> = Vec::new();
            for (from_m, to_m) in decks {
                let first = self.point_at(&mut points, from_m);
                let last = self.point_at(&mut points, to_m);
                if first < last {
                    bridges.push(Span {
                        first,
                        last,
                        from_m: 0.0,
                        to_m: 0.0,
                        level: 1,
                    });
                }
            }
            if let Some(way) = self.ways.get_mut(lie.way) {
                way.points = points;
                way.bridges = bridges;
            }
        }
    }

    /// The tracks that trains run on, and those that lead on from them, such as sidings.
    fn on_train_lines(&self) -> BTreeSet<usize> {
        let mut met: BTreeMap<Meeting, Vec<usize>> = BTreeMap::new();
        let mut next: Vec<usize> = Vec::new();
        for (index, way) in self.ways.iter().enumerate() {
            if way.kind != RoadKind::Rail || way.one_way || way.on_pier {
                continue;
            }
            for at in way.points.iter().map(|at| meeting(*at)) {
                met.entry(at).or_default().push(index);
            }
            if way.trains != Trains::None {
                next.push(index);
            }
        }
        let mut found = BTreeSet::new();
        while let Some(index) = next.pop() {
            let Some(way) = self.ways.get(index).filter(|_| found.insert(index)) else {
                continue;
            };
            for at in way.points.iter().map(|at| meeting(*at)) {
                next.extend(met.get(&at).into_iter().flatten());
            }
        }
        found
    }

    /// How a track lies as it is.
    fn lie_of(&self, index: usize, way: &Way) -> Option<Lie> {
        let alongs = self.alongs(way);
        let mut lie = Lie {
            way: index,
            along_m: Vec::new(),
            lies_m: Vec::new(),
            forward_m: Vec::new(),
            back_m: Vec::new(),
            level_m: Vec::new(),
            points: Vec::new(),
        };
        for (number, (pair, along)) in way.points.windows(2).zip(alongs.windows(2)).enumerate() {
            let (&[a, b], &[from_m, to_m]) = (pair, along) else {
                continue;
            };
            // A bridge that the map knows goes straight from one end to the other.
            let deck = way
                .bridges
                .iter()
                .find(|span| (span.first..span.last).contains(&number))
                .and_then(|span| {
                    let end = |index: usize| {
                        let at = way.points.get(index)?;
                        Some((*alongs.get(index)?, f64::from(self.ground_m(*at))))
                    };
                    Some(super::Deck {
                        from: end(span.first)?,
                        to: end(span.last)?,
                    })
                });
            let parts = ((to_m - from_m) / LOOKED_AT_EVERY_M).ceil().max(1.0) as usize;
            for part in 0..=parts {
                let share = part as f64 / parts as f64;
                let at_m = from_m + (to_m - from_m) * share;
                let at = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
                let high_m =
                    deck.map_or_else(|| f64::from(self.ground_m(at)), |deck| deck.height_m(at_m));
                match lie.lies_m.last_mut() {
                    // The end of the stretch before. A deck there is the higher.
                    Some(last) if part == 0 => *last = last.max(high_m),
                    _ => {
                        lie.along_m.push(at_m);
                        lie.lies_m.push(high_m);
                    }
                }
                let place = lie.lies_m.len() - 1;
                if place == 0 {
                    lie.points.push((place, meeting(a)));
                } else if part == parts {
                    lie.points.push((place, meeting(b)));
                }
            }
        }
        lie.forward_m = lie.lies_m.clone();
        lie.back_m = lie.lies_m.clone();
        lie.level_m = lie.lies_m.clone();
        (lie.lies_m.len() > 1).then_some(lie)
    }
}

/// Carries the heights along every track, and from each to those that it meets.
fn carry_on(lies: &mut [Lie], steepest: f64, is_ramp: bool) {
    // What comes to each meeting, and on which track.
    let mut met: BTreeMap<Meeting, Vec<(usize, f64)>> = BTreeMap::new();
    for (number, lie) in lies.iter().enumerate() {
        let end = lie.lies_m.len() - 1;
        for (place, at) in &lie.points {
            let high_m = match *place {
                0 => lie.back_m.first().copied().unwrap_or(0.0),
                place if place == end => lie.forward_m.last().copied().unwrap_or(0.0),
                place => lie.wanted_m(place, is_ramp),
            };
            met.entry(*at).or_default().push((number, high_m));
        }
    }
    for (number, lie) in lies.iter_mut().enumerate() {
        let end = lie.lies_m.len() - 1;
        let mut from_m = vec![f64::NEG_INFINITY; lie.lies_m.len()];
        for (place, at) in &lie.points {
            // A track that joins on the way does not say on which side of a dip it is.
            if !is_ramp && *place != 0 && *place != end {
                continue;
            }
            let others = met.get(at).into_iter().flatten();
            for (_, high_m) in others.filter(|(other, _)| *other != number) {
                if let Some(from_m) = from_m.get_mut(*place) {
                    *from_m = from_m.max(*high_m);
                }
            }
        }
        lie.carry(&from_m, steepest);
    }
}

/// The stretches of a track over dips and up ramps, from the ground on one side to that on the other, in metres
/// along it.
fn dips_of(lie: &Lie) -> Vec<(f64, f64)> {
    let above_m: Vec<f64> = lie
        .lies_m
        .iter()
        .zip(&lie.level_m)
        .map(|(lies_m, level_m)| level_m - lies_m)
        .collect();
    let end = above_m.len();
    let mut dips = Vec::new();
    let mut from = 0;
    while from < end {
        let to = (from..end)
            .find(|index| {
                above_m
                    .get(*index)
                    .is_none_or(|above_m| *above_m < ON_GROUND_M)
            })
            .unwrap_or(end);
        let run = above_m.get(from..to).unwrap_or_default();
        // One that goes on beyond an end of the track counts whatever its depth here, as it may
        // be deeper there.
        let is_deep = run.iter().any(|above_m| *above_m >= DIP_LEAST_M);
        if is_deep || (!run.is_empty() && (from == 0 || to == end)) {
            let first_m = lie.along_m.get(from.saturating_sub(1));
            let last_m = lie.along_m.get(to.min(end - 1));
            dips.extend(first_m.copied().zip(last_m.copied()));
        }
        from = to + 1;
    }
    dips
}

#[cfg(test)]
mod tests {
    use super::super::trains::tests::{rules, track};
    use super::*;
    use crate::built::tests::Cutting;
    use crate::built::{METRES_PER_DEGREE, Position};
    use crate::sources::sentinel2::Mosaic;
    use ow_geo::GeoRect;

    /// A place so many metres east and north of the middle of the cutting.
    fn at(east_m: f64, north_m: f64) -> Position {
        let east_m_per_degree = METRES_PER_DEGREE * 34.05_f64.to_radians().cos();
        (
            -118.5 + east_m / east_m_per_degree,
            34.05 + north_m / METRES_PER_DEGREE,
        )
    }

    #[test]
    fn trains_go_over_a_cutting_level_in_however_many_pieces_the_track_is() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let lowest_m = |name: Option<&str>| {
            let mut city = City::new(bounds, &Cutting, &scene);
            city.run_on(&rules());
            // Points in the middle of the cutting, so that no two pieces are joined.
            city.add_segments(&[
                track(name, &[at(-300.0, 0.0), at(0.0, 0.0)]),
                track(name, &[at(0.0, 0.0), at(300.0, 0.0)]),
                track(name, &[at(0.0, 0.0), at(300.0, 40.0)]),
            ]);
            city.ways
                .iter()
                .flat_map(|way| city.laid(way, 0.0))
                .map(|point| point.height_m)
                .fold(f32::MAX, f32::min)
        };
        let low_m = lowest_m(Some("Coast Line"));
        assert!(low_m > 29.0, "{low_m}");
        // Nothing is known of a track that no trains run on.
        let low_m = lowest_m(None);
        assert!(low_m < 21.0, "{low_m}");
    }
}
