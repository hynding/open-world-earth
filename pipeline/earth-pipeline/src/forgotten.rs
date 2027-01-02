//! Roofs that were measured where the map has no building, and outlines for the plain ones.

use crate::roofs::squares_in;
use crate::sources::sentinel2::Mosaic;
use crate::sources::usgs::Heights;
use crate::survey::{SQUARE_M, Survey, Window};
use crate::wkb::Position;
use std::collections::{BTreeSet, HashMap};

/// A square that is under a roof.
pub const ROOF: u8 = 1;
/// One that is under the crown of a tree.
pub const CROWN: u8 = 2;
/// One that is under a road.
pub const ROAD: u8 = 4;
/// One that is under a roof or within a few metres of one.
pub const NEAR_ROOF: u8 = 8;

/// What is as high as this over the ground is no car or bush, and what is higher is no house the
/// map forgot, in metres.
const HOUSE_M: std::ops::Range<f32> = 2.2..30.0;
/// The smallest roof that counts as forgotten, in square metres.
const FORGOTTEN_LEAST_M2: f64 = 45.0;
/// How much greener than grey a place is in the picture where trees are and no roof, of 255.
const GREEN_LEAST: f32 = 4.0;
/// How far one square of a roof may be over or under the next, in metres, and how many squares
/// of a roof there are at the most.
const STEP_MOST_M: f32 = 2.0;
const SQUARES_MOST: usize = 4_000;
/// An outline is right if this share of it is roof, and no more than this one is under roads and
/// other buildings.
const FILLED_LEAST: f64 = 0.82;
const COVERED_MOST: f64 = 0.04;
/// A roof is round if so much of it is in a circle as large as it is: of a square 0.91 is.
const ROUND_FROM: f64 = 0.95;
/// The shortest side of a building that is added, and of a corner that is left out of one, and
/// how much of the roof it covers at the least, in squares of the survey.
const SIDE_LEAST: usize = 3;
const NOTCH_LEAST: usize = 2;
const ROOF_LEAST: usize = 20;
/// By how much the rectangle is turned from one try to the next, in degrees.
const TURN_DEG: usize = 2;

/// How far over its outline what covers the ground may reach, in squares: a wide road.
const BEYOND_SQUARES: i64 = 24;

/// A map of what of the town covers each square of the survey.
pub struct Cover {
    held: Window,
    marks: Vec<u8>,
}

impl Cover {
    /// A map with nothing on it yet, of what is in memory of a survey.
    pub fn new(survey: &Survey) -> Self {
        let held = survey.held();
        Self {
            held,
            marks: vec![0; held.count()],
        }
    }

    /// Whether what is at these places may cover a square of the map.
    pub fn reaches(&self, survey: &Survey, places: &[Position]) -> bool {
        let squares = places.iter().map(|at| survey.square_of(*at));
        let nothing = [(i64::MAX, i64::MAX), (i64::MIN, i64::MIN)];
        let [low, high] = squares.fold(nothing, |[low, high], (x, y)| {
            [(low.0.min(x), low.1.min(y)), (high.0.max(x), high.1.max(y))]
        });
        let Window { from, size } = self.held.wider(BEYOND_SQUARES);
        low.0 < from.0 + size.0 && high.0 >= from.0 && low.1 < from.1 + size.1 && high.1 >= from.1
    }

    /// The marks of a square. Off the map all is covered.
    pub fn get(&self, square: (i64, i64)) -> u8 {
        let marks = self.held.place(square).and_then(|it| self.marks.get(it));
        marks.copied().unwrap_or(ROOF | ROAD)
    }

    /// Marks a square.
    pub fn mark(&mut self, square: (i64, i64), what: u8) {
        if let Some(place) = self.held.place(square)
            && let Some(marks) = self.marks.get_mut(place)
        {
            *marks |= what;
        }
    }

    /// Marks the squares round one, so far, in metres.
    pub fn mark_round(&mut self, (x, y): (i64, i64), reach_m: f64, what: u8) {
        let reach = (reach_m / SQUARE_M).ceil() as i64;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                if (dx as f64).hypot(dy as f64) * SQUARE_M <= reach_m {
                    self.mark((x + dx, y + dy), what);
                }
            }
        }
    }

    /// Marks what is under a roof with this outline, and what is near it.
    pub fn add_roof(&mut self, survey: &Survey, ring: &[Position]) {
        for square in squares_in(survey, ring) {
            self.mark(square, ROOF);
            self.mark_round(square, 3.0, NEAR_ROOF);
        }
    }

    /// Marks what is under a road along a line, so far to either side, in metres.
    pub fn add_road(&mut self, survey: &Survey, line: &[Position], half_m: f64) {
        for (a, b) in line.iter().zip(line.iter().skip(1)) {
            let [a, b] = [a, b].map(|at| {
                let at = survey.square_of(*at);
                (at.0 as f64, at.1 as f64)
            });
            let steps = (b.0 - a.0).hypot(b.1 - a.1).ceil().max(1.0);
            for step in 0..=steps as i64 {
                let t = step as f64 / steps;
                let at = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                self.mark_round((at.0 as i64, at.1 as i64), half_m, ROAD);
            }
        }
    }
}

/// How green a place is in the picture: how much its green is over its red and blue.
fn greenness(scene: &Mosaic, at: Position) -> f32 {
    let seen = scene.sample(at.1.to_radians(), at.0.to_radians(), 10.0);
    seen.map_or(0.0, |([red, green, blue], _)| green - (red + blue) / 2.0)
}

/// The smooth parts of roofs in what is in memory of a survey that no building of the town is
/// under.
pub fn forgotten(
    survey: &Survey,
    cover: &Cover,
    ground: &(dyn Heights + Sync),
    scene: &Mosaic,
) -> Vec<Vec<(i64, i64)>> {
    let height = |square: (i64, i64)| -> Option<f32> {
        if cover.get(square) & (NEAR_ROOF | ROAD) != 0 {
            return None;
        }
        let seen = survey.at(square)?;
        // Under a roof the laser finds no ground.
        if seen.soft > 0.34 || seen.is_bridge || seen.is_water || seen.ground_m.is_some() {
            return None;
        }
        let at = survey.middle_of(square);
        let over = seen.top_m - ground.sample(at.1, at.0)?;
        HOUSE_M.contains(&over).then_some(seen.top_m)
    };
    // What is smooth there: a square whose neighbours are roof too and go on in a line.
    let mut smooth: HashMap<(i64, i64), f32> = HashMap::new();
    for square in survey.held().squares() {
        let Some(top) = height(square) else { continue };
        let (x, y) = square;
        let line = |a, b| Some(((height(a)? + height(b)?) * 0.5 - top).abs() < 0.3);
        let is_smooth = line((x - 1, y), (x + 1, y)) == Some(true)
            && line((x, y - 1), (x, y + 1)) == Some(true);
        if is_smooth && greenness(scene, survey.middle_of(square)) < GREEN_LEAST {
            smooth.insert(square, top);
        }
    }
    let mut left: Vec<(i64, i64)> = smooth.keys().copied().collect();
    left.sort_unstable();
    let mut patches = Vec::new();
    for first in left {
        let Some(top) = smooth.remove(&first) else {
            continue;
        };
        let (mut patch, mut next) = (Vec::new(), vec![(first, top)]);
        while let Some((square, top)) = next.pop() {
            patch.push(square);
            let (x, y) = square;
            for beside in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if smooth.get(&beside).is_some_and(|it| (it - top).abs() < 1.2)
                    && let Some(top) = smooth.remove(&beside)
                {
                    next.push((beside, top));
                }
            }
        }
        // The smooth part of a roof is a square narrower on all sides than the roof.
        let side_m = (patch.len() as f64).sqrt() * SQUARE_M + 2.0 * SQUARE_M;
        if side_m * side_m >= FORGOTTEN_LEAST_M2 && patch.len() >= 9 {
            patches.push(patch);
        }
    }
    patches
}

/// How large the roof is that a smooth part was found of, in square metres: it is a square of
/// the survey wider on all sides.
pub fn patch_m2(patch: &[(i64, i64)]) -> f64 {
    ((patch.len() as f64).sqrt() * SQUARE_M + 2.0 * SQUARE_M).powi(2)
}

/// The squares round a roof, turned by an angle and laid in columns and rows of their own, each
/// with what it is worth to have it inside the outline.
struct Turned {
    sine_cosine: (f64, f64),
    /// Where the first column and row are.
    from: (f64, f64),
    columns: usize,
    rows: usize,
    /// The sums of the worths of all that is west and south of each corner of a square.
    sums: Vec<i32>,
}

/// Columns and rows from the first to before the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Part {
    columns: (usize, usize),
    rows: (usize, usize),
}

impl Part {
    fn wide(self) -> usize {
        self.columns.1 - self.columns.0
    }

    fn high(self) -> usize {
        self.rows.1 - self.rows.0
    }
}

impl Turned {
    fn new(roof: &BTreeSet<(i64, i64)>, worth: &dyn Fn((i64, i64)) -> i32, degrees: usize) -> Self {
        let (sin, cos) = (degrees as f64).to_radians().sin_cos();
        let none = [f64::INFINITY, f64::NEG_INFINITY];
        let (mut along, mut across) = (none, none);
        for (x, y) in roof {
            let (x, y) = (*x as f64 + 0.5, *y as f64 + 0.5);
            let (u, v) = (x * cos + y * sin, y * cos - x * sin);
            along = [along[0].min(u), along[1].max(u)];
            across = [across[0].min(v), across[1].max(v)];
        }
        let many = |[from, to]: [f64; 2]| (to - from).ceil().max(0.0) as usize + 1;
        let mut turned = Self {
            sine_cosine: (sin, cos),
            from: (along[0] - 0.5, across[0] - 0.5),
            columns: many(along),
            rows: many(across),
            sums: Vec::new(),
        };
        let wide = turned.columns + 1;
        turned.sums = vec![0; wide * (turned.rows + 1)];
        for row in 0..turned.rows {
            let mut sum = 0;
            for column in 0..turned.columns {
                let (x, y) = turned.back((column as f64 + 0.5, row as f64 + 0.5));
                sum += worth((x.floor() as i64, y.floor() as i64));
                let below = turned.sum(column + 1, row);
                if let Some(into) = turned.sums.get_mut((row + 1) * wide + column + 1) {
                    *into = below + sum;
                }
            }
        }
        turned
    }

    /// Where a place in the columns and rows is in the squares of the survey.
    fn back(&self, (column, row): (f64, f64)) -> (f64, f64) {
        let (sin, cos) = self.sine_cosine;
        let (u, v) = (self.from.0 + column, self.from.1 + row);
        (u * cos - v * sin, u * sin + v * cos)
    }

    fn sum(&self, column: usize, row: usize) -> i32 {
        let at = row * (self.columns + 1) + column;
        self.sums.get(at).copied().unwrap_or(0)
    }

    fn worth(&self, part: Part) -> i32 {
        let ((x0, x1), (y0, y1)) = (part.columns, part.rows);
        self.sum(x1, y1) - self.sum(x0, y1) - self.sum(x1, y0) + self.sum(x0, y0)
    }

    /// The rectangle that is worth most.
    fn best(&self) -> Option<(i32, Part)> {
        let mut best: Option<(i32, Part)> = None;
        for x0 in 0..self.columns {
            for x1 in x0 + 1..=self.columns {
                // The best stretch of rows is found in one go: a start is given up once all
                // since it is worth nothing.
                let mut y0 = 0;
                for y1 in 1..=self.rows {
                    let part = Part {
                        columns: (x0, x1),
                        rows: (y0, y1),
                    };
                    let worth = self.worth(part);
                    if best.is_none_or(|(most, _)| worth > most) {
                        best = Some((worth, part));
                    }
                    if worth <= 0 {
                        y0 = y1;
                    }
                }
            }
        }
        best
    }

    /// The corner of a rectangle that is worth least, if the outline is better without it: for
    /// a roof in the shape of an L.
    fn worst_corner(&self, of: Part) -> Option<Part> {
        let mut worst: Option<(i32, Part)> = None;
        for wide in NOTCH_LEAST..of.wide().saturating_sub(NOTCH_LEAST) {
            for high in NOTCH_LEAST..of.high().saturating_sub(NOTCH_LEAST) {
                let ((x0, x1), (y0, y1)) = (of.columns, of.rows);
                for columns in [(x0, x0 + wide), (x1 - wide, x1)] {
                    for rows in [(y0, y0 + high), (y1 - high, y1)] {
                        let part = Part { columns, rows };
                        let worth = self.worth(part);
                        if worth < 0 && worst.is_none_or(|(least, _)| worth < least) {
                            worst = Some((worth, part));
                        }
                    }
                }
            }
        }
        worst.map(|(_, part)| part)
    }

    /// The corners of a rectangle less one of its own corners, in the squares of the survey.
    fn ring(&self, of: Part, less: Option<Part>) -> Vec<(f64, f64)> {
        let ((x0, x1), (y0, y1)) = (of.columns, of.rows);
        let mut ring = Vec::new();
        for (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
            match less.filter(|it| {
                (it.columns.0 == x || it.columns.1 == x) && (it.rows.0 == y || it.rows.1 == y)
            }) {
                None => ring.push((x, y)),
                Some(less) => {
                    let across = |(a, b): (usize, usize), at| if a == at { b } else { a };
                    let (inner_x, inner_y) = (across(less.columns, x), across(less.rows, y));
                    let corner = [(x, inner_y), (inner_x, inner_y), (inner_x, y)];
                    // Against the clock, as the others go.
                    if (x == x0) == (y == y0) {
                        ring.extend(corner);
                    } else {
                        ring.extend(corner.iter().rev());
                    }
                }
            }
        }
        ring.iter()
            .map(|(x, y)| self.back((*x as f64, *y as f64)))
            .collect()
    }
}

/// Whether squares fill a circle, as the lid of a tank does.
fn is_round(squares: &BTreeSet<(i64, i64)>) -> bool {
    let many = squares.len().max(1) as f64;
    let sum = squares.iter().fold((0.0, 0.0), |sum, (x, y)| {
        (sum.0 + *x as f64, sum.1 + *y as f64)
    });
    let middle = (sum.0 / many, sum.1 / many);
    let radius = (many / std::f64::consts::PI).sqrt();
    let within = squares
        .iter()
        .filter(|(x, y)| (*x as f64 - middle.0).hypot(*y as f64 - middle.1) <= radius)
        .count();
    within as f64 >= many * ROUND_FROM
}

/// The outline of the roof that a smooth part belongs to, if that is a rectangle or an L clear of
/// roads and of other buildings.
pub fn outline(
    survey: &Survey,
    cover: &Cover,
    ground: &(dyn Heights + Sync),
    patch: &[(i64, i64)],
) -> Option<Vec<Position>> {
    let over = |square: (i64, i64)| -> Option<(f32, bool)> {
        let seen = survey.at(square)?;
        let at = survey.middle_of(square);
        let over_m = seen.top_m - ground.sample(at.1, at.0)?;
        Some((
            seen.top_m,
            seen.soft <= 0.5 && HOUSE_M.contains(&over_m) && cover.get(square) & ROOF == 0,
        ))
    };
    let mut roof: BTreeSet<(i64, i64)> = patch.iter().copied().collect();
    let mut next: Vec<(i64, i64)> = patch.to_vec();
    while let Some(square) = next.pop() {
        let Some((top_m, _)) = over(square) else {
            continue;
        };
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            // A square that no light came back from does not end a roof.
            let beside = [1, 2].map(|far| (square.0 + dx * far, square.1 + dy * far));
            let Some((beside, (there_m, true))) =
                beside.iter().find_map(|it| Some((*it, over(*it)?)))
            else {
                continue;
            };
            if (there_m - top_m).abs() < STEP_MOST_M && roof.insert(beside) {
                next.push(beside);
            }
        }
        if roof.len() > SQUARES_MOST {
            return None;
        }
    }
    // A square with no height is worth nothing either way.
    let worth = |square: (i64, i64)| match (roof.contains(&square), cover.get(square)) {
        (true, _) => 1,
        (false, marks) if marks & (ROAD | ROOF) != 0 => -3,
        (false, _) => -i32::from(survey.at(square).is_some()),
    };
    if is_round(&roof) {
        return None;
    }
    let (_, turned, part, less) = (0..90)
        .step_by(TURN_DEG)
        .filter_map(|degrees| {
            let turned = Turned::new(&roof, &worth, degrees);
            // All of it may be worth less than the best part until its corner is taken off.
            let all = Part {
                columns: (0, turned.columns),
                rows: (0, turned.rows),
            };
            let parts = [turned.best()?.1, all].map(|part| {
                let less = turned.worst_corner(part);
                let worth = turned.worth(part) - less.map_or(0, |less| turned.worth(less));
                (worth, part, less)
            });
            let (most, part, less) = parts.into_iter().max_by_key(|(worth, _, _)| *worth)?;
            Some((most, turned, part, less))
        })
        .max_by_key(|(most, _, _, _)| *most)?;
    if part.wide().min(part.high()) < SIDE_LEAST {
        return None;
    }
    let corners = turned.ring(part, less);
    let ring: Vec<Position> = corners.iter().map(|at| survey.place_of(*at)).collect();
    let inside = squares_in(survey, &ring);
    if inside.iter().filter(|it| roof.contains(it)).count() < ROOF_LEAST {
        return None;
    }
    let count = |is: &dyn Fn((i64, i64)) -> bool| {
        let many = inside.iter().filter(|it| is(**it)).count();
        many as f64 / inside.len() as f64
    };
    let covered = count(&|it| cover.get(it) & (ROAD | ROOF) != 0);
    let filled = count(&|it| roof.contains(&it)) / count(&|it| survey.at(it).is_some());
    (covered <= COVERED_MOST && filled >= FILLED_LEAST).then_some(ring)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survey::made_up::{Flat, Stands, place, survey};

    /// The outlines of what stands there without a building, in metres from the corner.
    fn found(stands: &dyn Fn(f64, f64) -> Stands, known: &[[f64; 4]]) -> Vec<Vec<(f64, f64)>> {
        let survey = survey(stands);
        let scene = Mosaic::new(Vec::new());
        let mut cover = Cover::new(&survey);
        for [x0, y0, x1, y1] in known {
            let ring = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| place(*x, *y));
            cover.add_roof(&survey, &ring);
        }
        let patches = forgotten(&survey, &cover, &Flat, &scene);
        let rings = patches
            .iter()
            .filter_map(|patch| outline(&survey, &cover, &Flat, patch));
        let corner = place(0.0, 0.0);
        let step = (place(1.0, 0.0).0 - corner.0, place(0.0, 1.0).1 - corner.1);
        let metres = |at: &Position| ((at.0 - corner.0) / step.0, (at.1 - corner.1) / step.1);
        rings
            .map(|ring| ring.iter().map(metres).collect())
            .collect()
    }

    fn area_m2(ring: &[(f64, f64)]) -> f64 {
        let pairs = ring.iter().zip(ring.iter().cycle().skip(1));
        pairs.map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f64>() * 0.5
    }

    fn house(x: f64, y: f64) -> Stands {
        // 18 m by 12 m, turned by 30 degrees.
        let (sin, cos) = 30.0_f64.to_radians().sin_cos();
        let (x, y) = (x - 45.0, y - 45.0);
        let (u, v) = (x * cos + y * sin, y * cos - x * sin);
        (u.abs() < 9.0 && v.abs() < 6.0).then_some((5.0, false))
    }

    #[test]
    fn a_turned_house_the_map_forgot_is_found_as_large_as_it_is() {
        let found = found(&house, &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].len(), 4, "{found:?}");
        assert!((area_m2(&found[0]) - 216.0).abs() < 50.0, "{found:?}");
    }

    #[test]
    fn a_house_the_map_has_is_not_found_again() {
        assert!(found(&house, &[[30.0, 30.0, 60.0, 60.0]]).is_empty());
    }

    #[test]
    fn a_house_in_the_shape_of_an_l_has_six_corners() {
        let stands = |x: f64, y: f64| {
            let is_house = (30.0..51.0).contains(&x) && (30.0..51.0).contains(&y);
            (is_house && (x < 40.5 || y < 40.5)).then_some((4.0, false))
        };
        let found = found(&stands, &[]);
        assert_eq!(found.iter().map(Vec::len).max(), Some(6), "{found:?}");
        // 21 m each way without a corner of 10.5 m.
        assert!((area_m2(&found[0]) - 330.0).abs() < 60.0, "{found:?}");
    }

    #[test]
    fn round_roofs_trees_and_cars_are_left_alone() {
        let tank = |x: f64, y: f64| ((x - 45.0).hypot(y - 45.0) < 12.0).then_some((6.0, false));
        assert!(found(&tank, &[]).is_empty());
        let tree = |x: f64, y: f64| house(x, y).map(|(top_m, _)| (top_m, true));
        assert!(found(&tree, &[]).is_empty());
        let cars = |x: f64, y: f64| house(x, y).map(|_| (1.6, false));
        assert!(found(&cars, &[]).is_empty());
    }
}
