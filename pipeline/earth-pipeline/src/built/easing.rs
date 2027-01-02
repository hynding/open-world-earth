//! The last touches to the heights of bridges.
//!
//! What climbs to a bridge was lifted over the ground as it is, and a bank or a wall beside a
//! street is part of that: on a deck it would be a step. Here the low side of each is filled. And
//! a footway whose deck is about as high as a street ends at the edge of that and goes on at the
//! other, or its deck and its railings would stand across the street.

use super::clearance::Joined;
use super::{Cell, City, Deck, Meeting, Plan, RoadKind, Span, Way, cells, meeting};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// How steep a deck is left, as metres down for each along.
const STEEPEST: f64 = 0.16;
/// How steep a street is at the most, in the same way: what falls faster is a bank or a wall.
const STEEPEST_STREET: f64 = 0.36;
/// Less than this is left as it is, in metres, and so is less than this between two roads that
/// meet.
const LEAST_M: f64 = 0.05;
const MEET_WITHIN_M: f64 = 0.15;
/// How far beyond half the width of the widest street a crossing on a deck is level, in metres.
const CORNER_M: f64 = 4.0;
/// How far apart along a footway it is looked at, in metres.
const LOOKS_EVERY_M: f64 = 1.5;
/// How far inside the edge of a street a footway across it ends, in metres, and how much lower
/// and higher it is at the most.
const INSIDE_M: f64 = 0.4;
const LOWER_M: f64 = 1.3;
const HIGHER_M: f64 = 2.8;

impl City<'_> {
    /// Fills the low side of every step on a deck, and of those where a deck ends.
    pub(super) fn ease_decks(&mut self) {
        // The ways with decks, and those that meet them.
        let is_taken = |way: &Way| way.kind != RoadKind::Rail && !way.on_pier;
        let mut on_decks: BTreeSet<Meeting> = BTreeSet::new();
        for way in self
            .ways
            .iter()
            .filter(|way| is_taken(way) && !way.bridges.is_empty())
        {
            on_decks.extend(way.points.iter().map(|at| meeting(*at)));
        }
        let mut joined = Joined::new();
        let mut alongs: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        for (index, way) in self.ways.iter().enumerate() {
            let is_near = |way: &Way| way.points.iter().any(|at| on_decks.contains(&meeting(*at)));
            if !is_taken(way) || !is_near(way) {
                continue;
            }
            alongs.insert(index, self.alongs(way));
            for (number, at) in way.points.iter().enumerate() {
                joined
                    .entry(meeting(*at))
                    .or_default()
                    .push((index, number));
            }
        }
        let own_m = |index: usize, number: usize| {
            let (way, alongs) = (self.ways.get(index)?, alongs.get(&index)?);
            Some(self.point_height_m(way, alongs, number))
        };
        let mut heights: BTreeMap<Meeting, f64> = BTreeMap::new();
        for (at, ways) in &joined {
            let all = ways
                .iter()
                .filter_map(|(index, number)| own_m(*index, *number));
            heights.insert(*at, all.fold(f64::NEG_INFINITY, f64::max));
        }
        let is_deck = |ways: &[(usize, usize)]| {
            ways.iter().any(|(index, number)| {
                let way = self.ways.get(*index);
                way.is_some_and(|way| {
                    way.is_bridge(*number)
                        || number.checked_sub(1).is_some_and(|it| way.is_bridge(it))
                })
            })
        };
        // How wide the widest street at a place is, in metres, and how many ways lead from there,
        // if streets cross there on a deck.
        let crossing_of = |at: &Meeting| {
            let none = (0.0, 0);
            let Some(ways) = joined.get(at).filter(|ways| is_deck(ways)) else {
                return none;
            };
            ways.iter().fold(none, |(wide_m, legs), (index, number)| {
                let street = self
                    .ways
                    .get(*index)
                    .filter(|way| !matches!(way.kind, RoadKind::Path | RoadKind::Motorway));
                street.map_or((wide_m, legs), |way| {
                    let ends = [*number == 0, number + 1 == way.points.len()];
                    let leads = ends.iter().filter(|is_end| !**is_end).count();
                    (f64::max(wide_m, f64::from(way.width_m)), legs + leads)
                })
            })
        };
        let millimetres = |height_m: f64| (height_m * 1000.0).round() as i64;
        let mut raised: BTreeSet<Meeting> = BTreeSet::new();
        let mut open: BinaryHeap<(i64, Reverse<Meeting>)> = joined
            .iter()
            .filter(|(_, ways)| is_deck(ways))
            .filter_map(|(at, _)| Some((millimetres(*heights.get(at)?), Reverse(*at))))
            .collect();
        while let Some((high, Reverse(at))) = open.pop() {
            let high_m = high as f64 / 1000.0;
            for (index, number) in joined.get(&at).into_iter().flatten() {
                let (Some(way), Some(alongs)) = (self.ways.get(*index), alongs.get(index)) else {
                    continue;
                };
                // Steps and paths may be as steep as they like.
                if way.kind == RoadKind::Path {
                    continue;
                }
                // As far as the streets lie over each other, a crossing on a deck is level.
                let (wide_m, legs) = crossing_of(&at);
                let level_m = if legs > 2 {
                    wide_m * 0.5 + CORNER_M
                } else {
                    0.0
                };
                let down: Vec<usize> = (0..*number).rev().collect();
                let up: Vec<usize> = (number + 1..way.points.len()).collect();
                for side in [down, up] {
                    let mut before = *number;
                    for next in side {
                        let (Some(to), Some(at_m), Some(from_m), Some(to_m)) = (
                            way.points.get(next),
                            alongs.get(*number),
                            alongs.get(before),
                            alongs.get(next),
                        ) else {
                            break;
                        };
                        // A street up a hillside may be as steep as it is, but that is no wall.
                        let long_m = (to_m - from_m).abs().max(1e-6);
                        let falls = own_m(*index, before)
                            .zip(own_m(*index, next))
                            .map(|(from_m, to_m)| (from_m - to_m) / long_m)
                            .filter(|falls| (STEEPEST..STEEPEST_STREET).contains(falls));
                        let gone_m = ((to_m - at_m).abs() - level_m).max(0.0);
                        let wanted_m = high_m - falls.unwrap_or(STEEPEST) * gone_m.min(long_m);
                        let Some(held) = heights.get_mut(&meeting(*to)) else {
                            break;
                        };
                        if wanted_m > *held + LEAST_M {
                            *held = wanted_m;
                            raised.insert(meeting(*to));
                            open.push((millimetres(wanted_m), Reverse(meeting(*to))));
                        }
                        if (to_m - at_m).abs() >= level_m {
                            break;
                        }
                        before = next;
                    }
                }
            }
        }
        let mut eased: Vec<(usize, Way)> = Vec::new();
        for (index, alongs) in &alongs {
            let Some(way) = self.ways.get(*index) else {
                continue;
            };
            let by_m: Vec<f64> = (way.points.iter().enumerate())
                .map(|(number, at)| {
                    let at = meeting(*at);
                    let held_m = heights.get(&at).copied().unwrap_or(0.0);
                    let by_m = held_m - self.point_height_m(way, alongs, number);
                    let is_deck = joined.get(&at).is_some_and(|ways| is_deck(ways));
                    let counts = raised.contains(&at) || (is_deck && by_m > MEET_WITHIN_M);
                    if counts { by_m } else { 0.0 }
                })
                .collect();
            if by_m.iter().all(|by_m| *by_m < LEAST_M) {
                continue;
            }
            let at = |number: usize| by_m.get(number).copied().unwrap_or(0.0);
            let moved = self.moved(way, alongs, |stretch, share, _| {
                at(stretch) + (at(stretch + 1) - at(stretch)) * share
            });
            eased.push((*index, moved));
        }
        for (index, way) in eased {
            if let Some(old) = self.ways.get_mut(index) {
                *old = way;
            }
        }
    }

    /// Cuts footways where their decks are as high as a street.
    pub(super) fn clear_footways(&mut self) {
        let has_deck = |way: &Way| !way.bridges.is_empty();
        let mut near: BTreeMap<Cell, Vec<(usize, usize)>> = BTreeMap::new();
        let mut alongs: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        for (index, way) in self
            .ways
            .iter()
            .enumerate()
            .filter(|(_, way)| has_deck(way))
        {
            if way.kind != RoadKind::Path {
                continue;
            }
            alongs.insert(index, self.alongs(way));
            for pair in way.points.windows(2) {
                for (x, y) in cells(pair) {
                    for near_x in x - 1..=x + 1 {
                        for near_y in y - 1..=y + 1 {
                            near.entry((near_x, near_y)).or_default();
                        }
                    }
                }
            }
        }
        for (index, way) in self.ways.iter().enumerate() {
            if matches!(way.kind, RoadKind::Rail | RoadKind::Path) || way.on_pier {
                continue;
            }
            let mut is_near = false;
            for (number, pair) in way.points.windows(2).enumerate() {
                for cell in cells(pair) {
                    if let Some(list) = near.get_mut(&cell) {
                        list.push((index, number));
                        is_near = true;
                    }
                }
            }
            if is_near {
                alongs.insert(index, self.alongs(way));
            }
        }
        // Whether a place of a footway is on a street that is about as high.
        let is_on_street = |cell: Cell, at: Plan, high_m: f64| {
            let around = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (cell.0 + x, cell.1 + y)));
            let mut decks = around.filter_map(|cell| near.get(&cell)).flatten();
            decks.any(|(index, number)| {
                let (Some(way), Some(alongs)) = (self.ways.get(*index), alongs.get(index)) else {
                    return false;
                };
                let Some(&[a, b]) = way.points.get(*number..number + 2) else {
                    return false;
                };
                let (a, b) = (self.metric.metres(a), self.metric.metres(b));
                let along = (b.0 - a.0, b.1 - a.1);
                let long_m = along.0.hypot(along.1).max(1e-6);
                let gone_m = ((at.0 - a.0) * along.0 + (at.1 - a.1) * along.1) / long_m;
                let off_m = ((at.0 - a.0) * along.1 - (at.1 - a.1) * along.0).abs() / long_m;
                let is_on = (-0.5..=long_m + 0.5).contains(&gone_m)
                    && off_m < f64::from(way.width_m) * 0.5 - INSIDE_M;
                is_on && {
                    let at_m = alongs.get(*number).copied().unwrap_or(0.0) + gone_m;
                    let street_m = self.way_height_m(way, alongs, *number, at_m);
                    (-LOWER_M..HIGHER_M).contains(&(high_m - street_m))
                }
            })
        };
        let mut cut: Vec<(usize, Vec<Way>)> = Vec::new();
        for (index, alongs) in &alongs {
            let Some(way) = self
                .ways
                .get(*index)
                .filter(|way| way.kind == RoadKind::Path)
            else {
                continue;
            };
            let mut decks: Vec<(Deck, i8)> = Vec::new();
            let mut cleared: Vec<(f64, f64)> = Vec::new();
            for span in &way.bridges {
                for number in span.first..span.last {
                    let (Some(&[a, b]), Some(&[from_m, to_m])) = (
                        way.points.get(number..number + 2),
                        alongs.get(number..number + 2),
                    ) else {
                        continue;
                    };
                    let long_m = to_m - from_m;
                    let parts = (long_m / LOOKS_EVERY_M).ceil().max(1.0) as usize;
                    let at_m = |part: f64| from_m + long_m * part / parts as f64;
                    let high_m = |at_m: f64| self.way_height_m(way, alongs, number, at_m);
                    for part in 0..parts {
                        let middle_m = at_m(part as f64 + 0.5);
                        let share = (middle_m - from_m) / long_m.max(1e-6);
                        let at = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
                        let cell = cells(&[at, at]).next().unwrap_or_default();
                        let (from_m, to_m) = (at_m(part as f64), at_m(part as f64 + 1.0));
                        if is_on_street(cell, self.metric.metres(at), high_m(middle_m)) {
                            cleared.push((from_m, to_m));
                            continue;
                        }
                        match decks.last_mut() {
                            // On with the same one.
                            Some((deck, _)) if part > 0 && (deck.to.0 - from_m).abs() < 1e-6 => {
                                deck.to = (to_m, high_m(to_m));
                            }
                            _ => decks.push((
                                Deck {
                                    from: (from_m, high_m(from_m)),
                                    to: (to_m, high_m(to_m)),
                                },
                                span.level,
                            )),
                        }
                    }
                }
            }
            if cleared.is_empty() {
                continue;
            }
            let mut left = way.clone();
            left.bridges.clear();
            for (deck, level) in decks {
                let spans = self.spans(&mut left.points, &[deck]);
                left.bridges
                    .extend(spans.into_iter().map(|span| Span { level, ..span }));
            }
            cut.push((*index, self.without(left, &cleared)));
        }
        for (index, parts) in cut {
            let mut parts = parts.into_iter();
            if let (Some(old), Some(first)) = (self.ways.get_mut(index), parts.next()) {
                *old = first;
            }
            // The others after all there are, whose numbers stay as they are.
            self.ways.extend(parts);
        }
    }

    /// What is left of a way without some parts of it, in metres along it: a way for each piece.
    /// One that nothing is left of lies on the ground.
    fn without(&self, way: Way, cleared: &[(f64, f64)]) -> Vec<Way> {
        let mut whole = way;
        for (from_m, to_m) in cleared {
            for at_m in [*from_m, *to_m] {
                let before = whole.points.len();
                let index = self.point_at(&mut whole.points, at_m);
                if whole.points.len() > before {
                    for span in &mut whole.bridges {
                        span.first += usize::from(span.first >= index);
                        span.last += usize::from(span.last >= index);
                    }
                }
            }
        }
        let alongs = self.alongs(&whole);
        let is_left = |number: usize| {
            let (Some(from_m), Some(to_m)) = (alongs.get(number), alongs.get(number + 1)) else {
                return false;
            };
            let middle_m = f64::midpoint(*from_m, *to_m);
            !cleared
                .iter()
                .any(|(from_m, to_m)| (*from_m..=*to_m).contains(&middle_m))
        };
        let mut parts: Vec<Way> = Vec::new();
        let mut from = 0;
        while from + 1 < whole.points.len() {
            if !is_left(from) {
                from += 1;
                continue;
            }
            let to = (from..whole.points.len()).find(|number| !is_left(*number));
            let to = to.unwrap_or(whole.points.len() - 1);
            let inside = whole
                .bridges
                .iter()
                .filter(|span| span.first >= from && span.last <= to);
            parts.push(Way {
                points: whole.points.get(from..=to).unwrap_or_default().to_vec(),
                bridges: inside
                    .map(|span| Span {
                        first: span.first - from,
                        last: span.last - from,
                        ..*span
                    })
                    .collect(),
                ..whole.clone()
            });
            from = to;
        }
        if parts.is_empty() {
            whole.bridges.clear();
            parts.push(whole);
        }
        parts
    }
}

#[cfg(test)]
mod tests {
    use crate::built::clearance::tests::{footway, laid, road};

    #[test]
    fn a_footway_ends_at_the_edge_of_a_street_on_a_deck() {
        let found = laid(&[
            road((-100.0, 0.0), (100.0, 0.0), &[(0.3, 0.7)]),
            footway((-40.0, -40.0), (40.0, 40.0), &[(0.0, 1.0)]),
        ]);
        assert_eq!(found.len(), 3);
        // The street is 10.5 m wide, and is crossed at 45 degrees.
        for part in &found[1..] {
            let long_m = part.last().unwrap().0;
            assert!((47.0..52.0).contains(&long_m), "{long_m}");
        }
    }
}
