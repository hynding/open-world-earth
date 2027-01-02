//! Room under bridges.
//!
//! The map says where a road is on a bridge, and the ground how high its ends are. At a freeway
//! junction that is not enough: a deck from one bank to the other lies on the road it crosses, or
//! on the deck below it. Here a deck is lifted until there is room for a lorry under it, and what
//! joins it climbs to it, along the bridge, along the road before it and along those that meet
//! there.

use super::{Cell, City, Deck, Meeting, Position, SAME_POINT_M, Way, cells, crossing, meeting};
use ow_built::RoadKind;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// How high the surface of a deck is over the road it crosses once it is lifted, in metres: room
/// for a lorry, and the deck.
const OVER_ROAD_M: f64 = 5.4;
/// The same over a railway, whose wires and cars are higher.
const OVER_RAIL_M: f64 = 7.0;
/// The same of a footbridge, whose deck is thinner.
const FOOT_OVER_ROAD_M: f64 = 4.9;
/// A deck that leaves nearly enough room stays where it is, in metres.
const NEARLY_M: f64 = 0.7;
/// How steeply at the most what was lifted climbs, as metres up for each along: a freeway, other
/// streets, and ways for people on foot.
const CLIMBS: (f64, f64, f64) = (0.05, 0.07, 0.12);
/// How steeply at the most a footbridge comes down to a street it ends at, as metres down for each
/// along: as `easing` leaves it, which fills what is steeper. The street stays where it is.
const COMES_DOWN: f64 = 0.155;
/// How far beyond the edge of the road below a deck is still as high as it is over its middle, in
/// metres.
const LEVEL_BEYOND_M: f64 = 4.0;
/// Two decks of one road that are nearer to each other than this are one, in metres.
const GAP_M: f64 = 1.0;
/// How far apart along a road that climbs its height is given, in metres.
const EVERY_M: f64 = 6.0;
/// Less than this is not lifted, in metres.
const LEAST_M: f64 = 0.05;
/// What was on the ground and is no more than this above it stays there, in metres: a slab leads
/// onto the deck from there, and no railing shuts the street off from what is beside it.
const DECK_FROM_M: f64 = 0.15;
/// How many times over decks are lifted: one that was may come too near to another over it.
const ROUNDS: usize = 5;
/// How far along itself a ramp that winds is when it crosses itself, in metres, at the least.
const WINDS_M: f64 = 80.0;
/// How much higher or lower than a street on a deck a footway across it is at the most when it is
/// a crosswalk, in metres.
const CROSSWALK_M: f64 = 1.3;
/// Two ways that meet this near to where they cross are at one height there, in metres.
const MEET_WITHIN_M: f64 = 9.0;

/// Where a deck lies too low: the way it is on, how far along that it crosses the other, how much
/// it has to be lifted, and how far to each side it is level, all in metres.
#[derive(Debug, Clone, Copy)]
struct Low {
    way: usize,
    along_m: f64,
    lift_m: f64,
    level_m: f64,
}

/// How one low deck lifts a way: how far from the crossing some places along the way are, in
/// metres of road.
struct Lifter {
    low: Low,
    climbs: f64,
    /// Whether it is a footbridge that is lifted.
    on_foot: bool,
    away_m: Vec<(f64, f64)>,
}

impl Lifter {
    /// How far the lift reaches from the crossing, in metres of road.
    fn reach_m(low: &Low, climbs: f64) -> f64 {
        low.level_m + 1.5 * low.lift_m / climbs
    }

    /// How much higher a place so far along the way is for it, in metres. It rises gently from
    /// nothing and ends level, and is steepest half way.
    fn lift_m(&self, along_m: f64) -> f64 {
        let away_m = self
            .away_m
            .iter()
            .map(|(at_m, away_m)| away_m + (along_m - at_m).abs())
            .fold(f64::INFINITY, f64::min);
        let ramp_m = Self::reach_m(&self.low, self.climbs) - self.low.level_m;
        let share = (1.0 - (away_m - self.low.level_m) / ramp_m).clamp(0.0, 1.0);
        self.low.lift_m * share * share * (3.0 - 2.0 * share)
    }
}

/// Where a footway comes to what is not lifted for it, in metres: how far along the footway, how
/// high that is, and how far from its middle it is level.
#[derive(Debug, Clone, Copy)]
struct Stays {
    along_m: f64,
    height_m: f64,
    level_m: f64,
}

/// The ways that have a point at each place, each with the number of the point.
pub(super) type Joined = BTreeMap<Meeting, Vec<(usize, usize)>>;

fn climbs(kind: RoadKind) -> f64 {
    match kind {
        RoadKind::Motorway => CLIMBS.0,
        RoadKind::Path => CLIMBS.2,
        _ => CLIMBS.1,
    }
}

/// Whether a way may be lifted, and its decks are looked at. Railways have ramps of their own.
fn is_lifted(way: &Way) -> bool {
    way.kind != RoadKind::Rail && !way.on_pier
}

impl City<'_> {
    /// Lifts the decks that leave no room for what passes under them.
    pub(super) fn clear_bridges(&mut self) {
        for _ in 0..ROUNDS {
            let lows = self.low_decks();
            if lows.is_empty() {
                return;
            }
            self.lift(&lows);
        }
    }

    /// How high a way is at a place along one of its stretches, in metres.
    pub(super) fn way_height_m(&self, way: &Way, alongs: &[f64], number: usize, at_m: f64) -> f64 {
        let along = |index: usize| alongs.get(index).copied().unwrap_or(0.0);
        let over = |index: usize| {
            let mut spans = way.bridges.iter();
            spans.find(|span| (span.first..span.last).contains(&index))
        };
        if let Some(span) = over(number) {
            let deck = Deck {
                from: (along(span.first), f64::from(span.from_m)),
                to: (along(span.last), f64::from(span.to_m)),
            };
            return deck.height_m(at_m);
        }
        let (Some(a), Some(b)) = (way.points.get(number), way.points.get(number + 1)) else {
            return 0.0;
        };
        let long_m = (along(number + 1) - along(number)).max(1e-6);
        let share = ((at_m - along(number)) / long_m).clamp(0.0, 1.0);
        let at = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
        f64::from(self.beside_m(way.width_m, *a, *b, at))
    }

    /// How high a way is at one of its points, in metres: the higher of both stretches there.
    pub(super) fn point_height_m(&self, way: &Way, alongs: &[f64], number: usize) -> f64 {
        let at_m = alongs.get(number).copied().unwrap_or(0.0);
        let before = number.checked_sub(1);
        let after = (number + 1 < way.points.len()).then_some(number);
        [before, after]
            .into_iter()
            .flatten()
            .map(|stretch| self.way_height_m(way, alongs, stretch, at_m))
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// The decks that lie too low over something.
    fn low_decks(&self) -> Vec<Low> {
        let mut near: BTreeMap<Cell, Vec<(usize, usize)>> = BTreeMap::new();
        let decks = |way: &Way| {
            let numbers = way.bridges.iter().flat_map(|span| span.first..span.last);
            numbers.collect::<BTreeSet<usize>>()
        };
        let bridged: Vec<(usize, &Way)> = self
            .ways
            .iter()
            .enumerate()
            .filter(|(_, way)| is_lifted(way) && !way.bridges.is_empty())
            .collect();
        for (_, way) in &bridged {
            for number in decks(way) {
                for cell in cells(way.points.get(number..number + 2).unwrap_or_default()) {
                    near.entry(cell).or_default();
                }
            }
        }
        for (index, way) in self.ways.iter().enumerate() {
            if way.kind == RoadKind::Path || way.on_pier {
                continue;
            }
            for (number, pair) in way.points.windows(2).enumerate() {
                for cell in cells(pair) {
                    if let Some(list) = near.get_mut(&cell) {
                        list.push((index, number));
                    }
                }
            }
        }
        let mut alongs: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        let mut lows = Vec::new();
        for (index, way) in &bridged {
            for number in decks(way) {
                let Some(pair) = way.points.get(number..number + 2) else {
                    continue;
                };
                let others: BTreeSet<(usize, usize)> = cells(pair)
                    .filter_map(|cell| near.get(&cell))
                    .flatten()
                    .copied()
                    .collect();
                for (other, stretch) in others {
                    let found = self.low_over((*index, number), (other, stretch), &mut alongs);
                    lows.extend(found);
                }
            }
        }
        lows
    }

    /// Whether the deck of one way lies too low over a stretch of another that it crosses.
    fn low_over(
        &self,
        (index, number): (usize, usize),
        (other_index, stretch): (usize, usize),
        known: &mut BTreeMap<usize, Vec<f64>>,
    ) -> Option<Low> {
        let (way, other) = (self.ways.get(index)?, self.ways.get(other_index)?);
        let &[a, b] = way.points.get(number..number + 2)? else {
            return None;
        };
        let &[c, d] = other.points.get(stretch..stretch + 2)? else {
            return None;
        };
        let plan =
            |one: Position, two: Position| (self.metric.metres(one), self.metric.metres(two));
        let (share, across) = crossing(plan(a, b), plan(c, d))?;
        let at = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
        // Two ways that meet there, one end on the other, are one road.
        let here: Vec<Meeting> = self.meetings_within(way, number, at);
        let there = self.meetings_within(other, stretch, at);
        if here.iter().any(|one| there.contains(one)) {
            return None;
        }
        for one in [index, other_index] {
            let way = self.ways.get(one)?;
            known.entry(one).or_insert_with(|| self.alongs(way));
        }
        let (own, others) = (known.get(&index)?, known.get(&other_index)?);
        let on = |alongs: &[f64], number: usize, share: f64| {
            let (from_m, to_m) = (alongs.get(number)?, alongs.get(number + 1)?);
            Some(from_m + (to_m - from_m) * share)
        };
        let (along_m, other_m) = (on(own, number, share)?, on(others, stretch, across)?);
        // A ramp that winds crosses itself, but not where it only bends.
        if index == other_index && (along_m - other_m).abs() < WINDS_M {
            return None;
        }
        let height_m = self.way_height_m(way, own, number, along_m);
        let under_m = self.way_height_m(other, others, stretch, other_m);
        let level_of = |way: &Way, number: usize| {
            let mut spans = way.bridges.iter();
            let span = spans.find(|span| (span.first..span.last).contains(&number));
            span.map_or(0, |span| span.level)
        };
        let (level, other_level) = (level_of(way, number), level_of(other, stretch));
        // A footway as high as the street it crosses goes over it on foot.
        let is_crosswalk = way.kind == RoadKind::Path && level == other_level;
        if is_crosswalk && (height_m - under_m).abs() < CROSSWALK_M {
            return None;
        }
        // Of two decks the map says which is over the other, or else the higher one is.
        let is_over = match level.cmp(&other_level) {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Less => false,
            std::cmp::Ordering::Equal => {
                (height_m, index) > (under_m, other_index) && level_of(other, stretch) != 0
            }
        };
        if !is_over {
            return None;
        }
        let over_m = match (way.kind, other.kind) {
            (_, RoadKind::Rail) => OVER_RAIL_M,
            (RoadKind::Path, _) => FOOT_OVER_ROAD_M,
            _ => OVER_ROAD_M,
        };
        let lift_m = under_m + over_m - height_m;
        (lift_m > NEARLY_M).then_some(Low {
            way: index,
            along_m,
            lift_m,
            level_m: f64::from(other.width_m) * 0.5 + LEVEL_BEYOND_M,
        })
    }

    /// The points of a way at both ends of one of its stretches that are near a place.
    fn meetings_within(&self, way: &Way, number: usize, at: Position) -> Vec<Meeting> {
        let ends = way.points.get(number..number + 2).unwrap_or_default();
        ends.iter()
            .filter(|end| self.metric.distance_m(**end, at) < MEET_WITHIN_M)
            .map(|end| meeting(*end))
            .collect()
    }

    /// Lifts decks, and what leads onto them.
    fn lift(&mut self, lows: &[Low]) {
        // The ways that are near enough to one of them to be lifted with it, by their points.
        let reach_m = |low: &Low| {
            let kind = self
                .ways
                .get(low.way)
                .map_or(RoadKind::Path, |way| way.kind);
            Lifter::reach_m(low, climbs(kind))
        };
        let mut around: BTreeSet<Cell> = BTreeSet::new();
        for low in lows {
            let Some(way) = self.ways.get(low.way) else {
                continue;
            };
            let alongs = self.alongs(way);
            let Some((at, _)) = self.place_along(&way.points, &alongs, low.along_m) else {
                continue;
            };
            let far_m = reach_m(low);
            let corner = |sign: f64| {
                self.metric
                    .position((at.0 + sign * far_m, at.1 + sign * far_m))
            };
            around.extend(cells(&[corner(-1.0), corner(1.0)]));
        }
        let own: BTreeSet<usize> = lows.iter().map(|low| low.way).collect();
        let mut joined = Joined::new();
        let mut alongs: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        for (index, way) in self
            .ways
            .iter()
            .enumerate()
            .filter(|(_, way)| is_lifted(way))
        {
            let is_near = |at: &Position| cells(&[*at, *at]).any(|cell| around.contains(&cell));
            if !own.contains(&index) && !way.points.iter().any(is_near) {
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
        let mut lifters: BTreeMap<usize, Vec<Lifter>> = BTreeMap::new();
        for low in lows {
            let Some(way) = self.ways.get(low.way) else {
                continue;
            };
            let (climbs, on_foot) = (climbs(way.kind), way.kind == RoadKind::Path);
            let mut low = *low;
            if on_foot && let Some(alongs) = alongs.get(&low.way) {
                // No higher than it can come down again, or every round would lift it further.
                let stays = self.stays_on(way, alongs, &joined);
                let room_m = self.room_to_climb_m(way, alongs, &stays, low.along_m);
                low.lift_m = low.lift_m.min(room_m);
                if low.lift_m < LEAST_M {
                    continue;
                }
            }
            let low = &low;
            let away = self.away_from(low, Lifter::reach_m(low, climbs), (&joined, &alongs));
            let mut by: BTreeMap<usize, Vec<(f64, f64)>> = BTreeMap::new();
            by.entry(low.way).or_default().push((low.along_m, 0.0));
            for (at, away_m) in away {
                // Nor is the way beyond what stays lifted from there.
                if on_foot && self.stays(at, &joined).is_some() {
                    continue;
                }
                for (index, number) in joined.get(&at).into_iter().flatten() {
                    if on_foot && !self.is_path(*index) {
                        continue;
                    }
                    let along_m = alongs.get(index).and_then(|alongs| alongs.get(*number));
                    if let Some(along_m) = along_m {
                        by.entry(*index).or_default().push((*along_m, away_m));
                    }
                }
            }
            for (index, away_m) in by {
                lifters.entry(index).or_default().push(Lifter {
                    low: *low,
                    climbs,
                    on_foot,
                    away_m,
                });
            }
        }
        // Where lifted ways meet they are as high as the highest of them, or there is a step.
        let mut highest: BTreeMap<Meeting, f64> = BTreeMap::new();
        for index in lifters.keys() {
            let (Some(way), Some(alongs)) = (self.ways.get(*index), alongs.get(index)) else {
                continue;
            };
            for (number, at) in way.points.iter().enumerate() {
                let high_m = self.point_height_m(way, alongs, number);
                let held = highest.entry(meeting(*at)).or_insert(high_m);
                *held = held.max(high_m);
            }
        }
        let lifted: Vec<(usize, Way)> = lifters
            .into_iter()
            .filter_map(|(index, lifters)| {
                let way = self.ways.get(index)?;
                let alongs = alongs.get(&index)?;
                let stays = self.stays_on(way, alongs, &joined);
                Some((
                    index,
                    self.climbing((way, alongs), &lifters, &highest, &stays),
                ))
            })
            .collect();
        for (index, way) in lifted {
            if let Some(old) = self.ways.get_mut(index) {
                *old = way;
            }
        }
    }

    /// How far along the roads every point is that is at most `reach_m` metres from where a low
    /// deck crosses, in metres.
    fn away_from(
        &self,
        low: &Low,
        reach_m: f64,
        (joined, alongs): (&Joined, &BTreeMap<usize, Vec<f64>>),
    ) -> BTreeMap<Meeting, f64> {
        let mut away: BTreeMap<Meeting, f64> = BTreeMap::new();
        let millimetres = |away_m: f64| (away_m * 1000.0) as u64;
        let mut open: BinaryHeap<Reverse<(u64, Meeting)>> = BinaryHeap::new();
        let mut reach = |at: Meeting, away_m: f64, open: &mut BinaryHeap<_>| {
            if away_m < reach_m && away.get(&at).is_none_or(|known| away_m < *known - 1e-3) {
                away.insert(at, away_m);
                open.push(Reverse((millimetres(away_m), at)));
            }
        };
        let own = self.ways.get(low.way).zip(alongs.get(&low.way));
        let on_foot = self.is_path(low.way);
        if let Some((way, own)) = own {
            // Only the points at both ends of its stretch: the others are reached from there.
            let next = own.partition_point(|at_m| *at_m < low.along_m);
            for index in [next.checked_sub(1), Some(next)].into_iter().flatten() {
                if let (Some(at), Some(at_m)) = (way.points.get(index), own.get(index)) {
                    reach(meeting(*at), (at_m - low.along_m).abs(), &mut open);
                }
            }
        }
        while let Some(Reverse((gone, at))) = open.pop() {
            let gone_m = gone as f64 / 1000.0;
            // What lies beyond a street stays on the ground too.
            if on_foot && self.stays(at, joined).is_some() {
                continue;
            }
            for (index, number) in joined.get(&at).into_iter().flatten() {
                let (Some(way), Some(alongs)) = (self.ways.get(*index), alongs.get(index)) else {
                    continue;
                };
                // No street is lifted for a footbridge that ends at it.
                if on_foot && way.kind != RoadKind::Path {
                    continue;
                }
                for next in [number.checked_sub(1), Some(number + 1)]
                    .into_iter()
                    .flatten()
                {
                    let (Some(to), Some(from_m), Some(to_m)) =
                        (way.points.get(next), alongs.get(*number), alongs.get(next))
                    else {
                        continue;
                    };
                    reach(meeting(*to), gone_m + (to_m - from_m).abs(), &mut open);
                }
            }
        }
        away
    }

    /// Whether a way is for people on foot.
    fn is_path(&self, index: usize) -> bool {
        (self.ways.get(index)).is_some_and(|way| way.kind == RoadKind::Path)
    }

    /// Whether a place is not lifted for a footbridge: a street is there, or footways part on the
    /// ground. Says how far from there it is level, in metres: half the width of the street.
    fn stays(&self, at: Meeting, joined: &Joined) -> Option<f64> {
        let there = joined.get(&at).map_or(&[][..], Vec::as_slice);
        let (mut arms, mut level_m) = (0, None);
        for (index, number) in there {
            let Some(way) = self.ways.get(*index) else {
                continue;
            };
            if way.kind != RoadKind::Path {
                let half_m = f64::from(way.width_m) * 0.5;
                level_m = Some(half_m.max(level_m.unwrap_or(0.0)));
                continue;
            }
            if (way.bridges.iter()).any(|span| span.first < *number && *number < span.last) {
                return level_m;
            }
            arms += usize::from(*number > 0) + usize::from(number + 1 < way.points.len());
        }
        level_m.or((arms > 2).then_some(0.0))
    }

    /// Where a footway comes to what stays as it is. Nothing for a street.
    fn stays_on(&self, way: &Way, alongs: &[f64], joined: &Joined) -> Vec<Stays> {
        if way.kind != RoadKind::Path {
            return Vec::new();
        }
        let points = way.points.iter().zip(alongs).enumerate();
        points
            .filter_map(|(number, (at, along_m))| {
                let level_m = self.stays(meeting(*at), joined)?;
                Some(Stays {
                    along_m: *along_m,
                    height_m: self.point_height_m(way, alongs, number),
                    level_m,
                })
            })
            .collect()
    }

    /// How much higher a footway may become at a place along it and still come down to what stays
    /// as it is, in metres.
    fn room_to_climb_m(&self, way: &Way, alongs: &[f64], stays: &[Stays], at_m: f64) -> f64 {
        let next = alongs.partition_point(|along_m| *along_m <= at_m);
        let stretch = next.clamp(1, alongs.len().saturating_sub(1).max(1)) - 1;
        let own_m = self.way_height_m(way, alongs, stretch, at_m);
        let highest_m = (stays.iter())
            .map(|one| {
                let away_m = (at_m - one.along_m).abs() - one.level_m;
                one.height_m + away_m.max(0.0) * COMES_DOWN
            })
            .fold(f64::INFINITY, f64::min);
        (highest_m - own_m).max(0.0)
    }

    /// A way that climbs to the decks that were lifted. `stays` is where a footway comes
    /// to what is not lifted for it.
    fn climbing(
        &self,
        (way, alongs): (&Way, &[f64]),
        lifters: &[Lifter],
        highest: &BTreeMap<Meeting, f64>,
        stays: &[Stays],
    ) -> Way {
        let most = |at_m: f64, on_foot: bool| {
            (lifters.iter())
                .filter(|lifter| lifter.on_foot == on_foot)
                .map(|lifter| lifter.lift_m(at_m))
                .fold(0.0, f64::max)
        };
        let lift_m = |at_m: f64| {
            let (with_streets_m, mut on_foot_m) = (most(at_m, false), most(at_m, true));
            if on_foot_m > with_streets_m {
                on_foot_m = on_foot_m.min(self.room_to_climb_m(way, alongs, stays, at_m));
            }
            with_streets_m.max(on_foot_m)
        };
        // What is added at both ends of a stretch to meet the others there.
        let meets_m = |number: usize, stretch: usize| {
            let at_m = alongs.get(number).copied().unwrap_or(0.0);
            let held = way.points.get(number).map(|at| meeting(*at));
            let held = held.and_then(|at| highest.get(&at)).copied();
            let own_m = self.way_height_m(way, alongs, stretch, at_m);
            held.filter(|_| lift_m(at_m) > LEAST_M)
                .map_or(0.0, |held_m| held_m - own_m)
        };
        self.moved(way, alongs, |stretch, share, at_m| {
            let (from_m, to_m) = (meets_m(stretch, stretch), meets_m(stretch + 1, stretch));
            lift_m(at_m) + from_m + (to_m - from_m) * share
        })
    }

    /// A way that is so much higher or lower along it, by what `by_m` says of a stretch, of how
    /// much of that is gone, and of how far along the way that is, in metres. Where it was on the
    /// ground and is no longer, it is on a deck.
    pub(super) fn moved(
        &self,
        way: &Way,
        alongs: &[f64],
        by_m: impl Fn(usize, f64, f64) -> f64,
    ) -> Way {
        let mut pieces: Vec<(Deck, i8)> = Vec::new();
        for (number, pair) in alongs.windows(2).enumerate() {
            let &[from_m, to_m] = pair else { continue };
            let mut spans = way.bridges.iter();
            let over = spans.find(|span| (span.first..span.last).contains(&number));
            let long_m = to_m - from_m;
            let parts = (long_m / EVERY_M).ceil().max(1.0) as usize;
            let moves: Vec<(f64, f64)> = (0..=parts)
                .map(|part| {
                    let share = part as f64 / parts as f64;
                    let at_m = from_m + long_m * share;
                    (at_m, by_m(number, share, at_m))
                })
                .collect();
            let is_moved =
                |moves: &[(f64, f64)]| moves.iter().any(|(_, by_m)| by_m.abs() > LEAST_M);
            let level = over.map_or(1, |span| span.level);
            let high = |(at_m, by_m): (f64, f64)| {
                (at_m, self.way_height_m(way, alongs, number, at_m) + by_m)
            };
            if !is_moved(&moves) {
                if over.is_some() {
                    let deck = Deck {
                        from: high((from_m, 0.0)),
                        to: high((to_m, 0.0)),
                    };
                    pieces.push((deck, level));
                }
                continue;
            }
            for pair in moves.windows(2) {
                let &[from, to] = pair else { continue };
                if over.is_none() && from.1.max(to.1) < DECK_FROM_M {
                    continue;
                }
                if to.0 - from.0 > SAME_POINT_M {
                    let deck = Deck {
                        from: high(from),
                        to: high(to),
                    };
                    pieces.push((deck, level));
                }
            }
        }
        let mut moved = way.clone();
        moved.bridges.clear();
        for (deck, level) in pieces {
            let mut spans = self.spans(&mut moved.points, &[deck]);
            for span in &mut spans {
                span.level = level;
            }
            moved.bridges.extend(spans);
        }
        self.close_gaps(&mut moved);
        moved
    }

    /// Has a deck reach the next one where hardly anything is between them, or the road would
    /// drop to the ground there and come up again.
    fn close_gaps(&self, way: &mut Way) {
        for index in 1..way.bridges.len() {
            let Some(&[before, next]) = way.bridges.get(index - 1..=index) else {
                continue;
            };
            let gap = way.points.get(before.last..=next.first);
            let is_gap = before.last < next.first;
            if is_gap
                && gap.is_some_and(|gap| self.length_m(gap) < GAP_M)
                && let Some(span) = way.bridges.get_mut(index - 1)
            {
                span.last = next.first;
                span.to_m = next.from_m;
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::built::tests::{Cutting, segment_at};
    use crate::sources::overture::Row;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    /// A road from one place to another, in metres east and north of the cutting's middle, with
    /// the parts of it that are on bridges.
    pub(in crate::built) fn road(from: (f64, f64), to: (f64, f64), bridges: &[(f64, f64)]) -> Row {
        let metric = super::super::Metric::at((-118.5, 34.05));
        let mut row = segment_at(&[metric.position(from), metric.position(to)]);
        let rules = bridges.iter().map(|(from, to)| {
            let flag = Value::List(vec![Value::Text("is_bridge".to_owned())]);
            let between = Value::List(vec![Value::Float(*from), Value::Float(*to)]);
            Value::Record(vec![
                ("values".to_owned(), flag),
                ("between".to_owned(), between),
            ])
        });
        row.push(("road_flags".to_owned(), Value::List(rules.collect())));
        row
    }

    /// The same of a footway.
    pub(in crate::built) fn footway(
        from: (f64, f64),
        to: (f64, f64),
        bridges: &[(f64, f64)],
    ) -> Row {
        let mut row = road(from, to, bridges);
        for (name, value) in &mut row {
            if name == "class" {
                *value = Value::Text("footway".to_owned());
            }
        }
        row
    }

    /// A road by its ends and the parts of it that are on bridges.
    pub(in crate::built) type Drawn<'a> = ((f64, f64), (f64, f64), &'a [(f64, f64)]);

    /// How high some roads are laid, each as places so far along and their heights, in metres.
    pub(in crate::built) fn city_of(roads: &[Drawn<'_>]) -> Vec<Vec<(f64, f64)>> {
        let rows = roads.iter().map(|(from, to, over)| road(*from, *to, over));
        laid(&rows.collect::<Vec<Row>>())
    }

    /// The same of rows of the source.
    pub(in crate::built) fn laid(rows: &[Row]) -> Vec<Vec<(f64, f64)>> {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_segments(rows);
        city.ways
            .iter()
            .map(|way| {
                let laid = city.laid(way, 0.0);
                let mut gone_m = 0.0;
                let mut before = laid[0].at;
                laid.iter()
                    .map(|point| {
                        gone_m += city.metric.distance_m(before, point.at);
                        before = point.at;
                        (gone_m, f64::from(point.height_m))
                    })
                    .collect()
            })
            .collect()
    }

    pub(in crate::built) fn height_at(line: &[(f64, f64)], along_m: f64) -> f64 {
        let next = line.partition_point(|(at_m, _)| *at_m < along_m);
        let (a, b) = (line[next - 1], line[next]);
        a.1 + (b.1 - a.1) * (along_m - a.0) / (b.0 - a.0)
    }

    #[test]
    fn a_deck_does_not_drop_to_the_ground_between_two_points_that_are_nearly_one() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let metric = super::super::Metric::at((-118.5, 34.05));
        let places = [200.0, 300.0, 300.04, 400.0].map(|east_m| metric.position((east_m, 0.0)));
        city.add_segments(&[segment_at(&places)]);
        let way = city.ways[0].clone();
        let alongs = city.alongs(&way);
        assert_eq!(alongs.len(), 4);
        let moved = city.moved(&way, &alongs, |_, _, _| 5.0);
        let lows = city.laid(&moved, 0.0);
        assert!(lows.iter().all(|point| point.height_m > 34.9), "{lows:?}");
    }

    #[test]
    fn a_deck_on_level_ground_climbs_over_the_road_it_crosses() {
        // The ground east of the cutting is level, at 30 m.
        let found = city_of(&[
            ((200.0, 0.0), (800.0, 0.0), &[(0.45, 0.55)]),
            ((500.0, -200.0), (500.0, 200.0), &[]),
        ]);
        let over_m = height_at(&found[0], 300.0) - height_at(&found[1], 200.0);
        assert!(
            (OVER_ROAD_M - 0.1..OVER_ROAD_M + 0.1).contains(&over_m),
            "{over_m}"
        );
        // Far from there it is on the ground, and nowhere on the way is it steep.
        assert!((height_at(&found[0], 50.0) - 30.0).abs() < 0.1);
        for pair in found[0].windows(2) {
            let long_m = pair[1].0 - pair[0].0;
            let steep = (pair[1].1 - pair[0].1).abs() / long_m.max(0.01);
            assert!(steep < CLIMBS.1 + 0.01, "{steep} at {} m", pair[0].0);
        }
    }

    #[test]
    fn roads_that_join_near_a_lifted_deck_climb_to_it() {
        let found = city_of(&[
            ((200.0, 0.0), (520.0, 0.0), &[(0.9, 1.0)]),
            ((520.0, 0.0), (800.0, 0.0), &[]),
            ((520.0, 0.0), (520.0, 300.0), &[]),
            ((500.0, -200.0), (500.0, 200.0), &[]),
        ]);
        let top_m = found[0].last().unwrap().1;
        assert!(top_m > 34.0, "{top_m}");
        for other in [1, 2] {
            assert!(
                (found[other][0].1 - top_m).abs() < 0.1,
                "{:?}",
                found[other][0]
            );
            assert!((found[other].last().unwrap().1 - 30.0).abs() < 0.1);
        }
    }

    #[test]
    fn a_deck_with_room_under_it_stays() {
        // Over the cutting, which is 10 m deep.
        let found = city_of(&[
            ((-100.0, 0.0), (100.0, 0.0), &[(0.3, 0.7)]),
            ((0.0, -200.0), (0.0, 200.0), &[]),
        ]);
        assert!((height_at(&found[0], 100.0) - 30.0).abs() < 0.3);
    }

    #[test]
    fn a_footbridge_comes_down_to_a_street_and_does_not_lift_it() {
        // It crosses a street, ends 45 m on at the lane of a car park, and a path goes on.
        let found = laid(&[
            footway((400.0, 0.0), (545.0, 0.0), &[(0.62, 0.8)]),
            footway((545.0, 0.0), (700.0, 0.0), &[]),
            road((545.0, -150.0), (545.0, 0.0), &[]),
            road((545.0, 0.0), (545.0, 150.0), &[]),
            road((500.0, -200.0), (500.0, 200.0), &[]),
        ]);
        for flat in &found[1..] {
            assert!(
                flat.iter().all(|(_, high_m)| (high_m - 30.0).abs() < 0.1),
                "{flat:?}"
            );
        }
        let bridge = &found[0];
        assert!((bridge.last().unwrap().1 - 30.0).abs() < 0.1, "{bridge:?}");
        assert!(height_at(bridge, 100.0) > 34.5, "{bridge:?}");
        for pair in bridge.windows(2) {
            let steep = (pair[1].1 - pair[0].1).abs() / (pair[1].0 - pair[0].0).max(0.01);
            assert!(steep < COMES_DOWN + 0.02, "{steep} at {} m", pair[0].0);
        }
    }
}
