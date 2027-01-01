//! What the roof of a building is like, from what was measured inside its outline.

use crate::survey::{SQUARE_M, Square, Survey};
use crate::wkb::Position;

/// A square counts as roof only if no more than this share of its points is soft: where trees
/// hang over a roof, it is not seen.
const SOFT_MOST: f32 = 0.5;
/// A roof is told from at least this many squares of it, and this share of those inside.
const SQUARES_LEAST: usize = 5;
const SEEN_LEAST: f64 = 0.25;
/// Three squares in a row lie on one slope if the middle one is no further off the line through
/// the others than this, in metres.
const BENT_MOST_M: f32 = 0.35;
/// How steep a slope is at the least and the most, as metres up for each metre.
const SLOPES: std::ops::Range<f32> = 0.12..1.3;
/// A roof is pitched if this share of what is not broken by edges slopes, and it rises so far,
/// in metres.
const SLOPING_LEAST: f64 = 0.5;
const RISE_LEAST_M: f32 = 0.5;
/// Where the top of a pitched roof is, its eaves among the squares by the walls, and the level
/// of a flat one, as shares of the squares by height: a few are chimneys, machines and twigs.
const TOP_AT: f64 = 0.95;
const EAVES_AT: f64 = 0.15;
const LEVEL_AT: f64 = 0.7;
/// A roof has gables if so much of what is by its walls is higher than this share of its rise.
const GABLE_ABOVE: f32 = 0.6;
const GABLES_LEAST: f64 = 0.09;
/// How many squares from a building the ground round it is looked for.
const GROUND_REACH: i64 = 6;

/// What was measured of a building.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoofSeen {
    /// How high its top is, in metres above the sea: the ridge of a pitched roof, or the level
    /// that most of a flat one has.
    pub top_m: f32,
    /// How far the roof rises over its eaves, in metres; 0 for a flat one.
    pub rise_m: f32,
    /// Whether it slopes.
    pub is_pitched: bool,
    /// Whether it has gables, if it slopes.
    pub is_gabled: bool,
    /// The share of it that is smooth, as roofs are and trees over them are not.
    pub smooth: f64,
    /// How high the ground beside it is, in metres above the sea, where it was measured.
    pub ground_m: Option<f32>,
}

/// The squares whose middles are in an outline.
pub fn squares_in(survey: &Survey, ring: &[Position]) -> Vec<(i64, i64)> {
    let corners = ring.iter().map(|at| survey.square_of(*at));
    let around = corners.fold(None, |around: Option<[i64; 2]>, (_, y)| {
        let [y0, y1] = around.unwrap_or([y, y]);
        Some([y0.min(y), y1.max(y)])
    });
    let Some([y0, y1]) = around else {
        return Vec::new();
    };
    let mut squares = Vec::new();
    for y in y0..=y1 {
        // Where the row through the middles of its squares crosses the outline.
        let north = survey.middle_of((0, y)).1;
        let mut crossed: Vec<f64> = ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .filter(|(a, b)| (a.1 > north) != (b.1 > north))
            .map(|(a, b)| (b.0 - a.0) * (north - a.1) / (b.1 - a.1) + a.0)
            .collect();
        crossed.sort_by(f64::total_cmp);
        for pair in crossed.as_chunks::<2>().0 {
            let [from, to] = pair.map(|east| survey.square_of((east, north)).0);
            squares.extend((from..=to).map(|x| (x, y)).filter(|square| {
                let east = survey.middle_of(*square).0;
                (pair[0]..pair[1]).contains(&east)
            }));
        }
    }
    squares
}

/// The value so far along a list once it is sorted, where `share` goes from 0 to 1.
pub fn at_share(values: &mut [f32], share: f64) -> Option<f32> {
    let place = ((values.len() as f64 * share) as usize).min(values.len().checked_sub(1)?);
    Some(*values.select_nth_unstable_by(place, f32::total_cmp).1)
}

/// What was measured of the building with this outline. `None` if too little of it was, or
/// trees hide it.
pub fn roof_seen(survey: &Survey, ring: &[Position]) -> Option<RoofSeen> {
    let squares = squares_in(survey, ring);
    let within: std::collections::HashSet<(i64, i64)> = squares.iter().copied().collect();
    let hard = |square: &(i64, i64)| -> Option<Square> {
        within
            .contains(square)
            .then(|| survey.at(*square))?
            .filter(|seen| seen.soft <= SOFT_MOST)
    };
    let mut all: Vec<f32> = Vec::with_capacity(squares.len());
    let mut by_walls: Vec<f32> = Vec::new();
    let (mut unbroken, mut sloping) = (0_usize, 0_usize);
    for square in &squares {
        let Some(seen) = hard(square) else { continue };
        all.push(seen.top_m);
        let (x, y) = *square;
        let beside = [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)];
        if beside.iter().any(|it| !within.contains(it)) {
            by_walls.push(seen.top_m);
        }
        let [Some(east), Some(west), Some(north), Some(south)] =
            beside.map(|it| hard(&it).map(|it| it.top_m))
        else {
            continue;
        };
        let bent = |a: f32, b: f32| ((a + b) * 0.5 - seen.top_m).abs() > BENT_MOST_M;
        if bent(east, west) || bent(north, south) {
            continue;
        }
        unbroken += 1;
        let across = 2.0 * SQUARE_M as f32;
        let slope = ((east - west) / across).hypot((north - south) / across);
        sloping += usize::from(SLOPES.contains(&slope));
    }
    if all.len() < SQUARES_LEAST || (all.len() as f64) < squares.len() as f64 * SEEN_LEAST {
        return None;
    }
    let top_m = at_share(&mut all, TOP_AT)?;
    let eaves_m = at_share(&mut by_walls, EAVES_AT).unwrap_or(top_m);
    let rise_m = top_m - eaves_m;
    let is_pitched = unbroken >= 3
        && sloping as f64 >= unbroken as f64 * SLOPING_LEAST
        && rise_m >= RISE_LEAST_M;
    let high = by_walls
        .iter()
        .filter(|height| **height > eaves_m + rise_m * GABLE_ABOVE)
        .count();
    Some(RoofSeen {
        top_m: if is_pitched {
            top_m
        } else {
            at_share(&mut all, LEVEL_AT)?
        },
        rise_m: if is_pitched { rise_m } else { 0.0 },
        is_pitched,
        is_gabled: is_pitched && high as f64 >= by_walls.len() as f64 * GABLES_LEAST,
        smooth: unbroken as f64 / squares.len().max(1) as f64,
        ground_m: ground_beside_m(survey, ring),
    })
}

/// How high the ground beside a building is: the middle of what was measured near its corners.
fn ground_beside_m(survey: &Survey, ring: &[Position]) -> Option<f32> {
    let mut found: Vec<f32> = ring
        .iter()
        .filter_map(|at| survey.ground_near_m(survey.square_of(*at), GROUND_REACH / 2))
        .collect();
    at_share(&mut found, 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survey::made_up::{place, survey};

    /// A house 15 m long and 9 m wide.
    const INSIDE: [std::ops::Range<f64>; 2] = [30.0..45.0, 30.0..39.0];

    fn ring() -> Vec<Position> {
        let [x, y] = INSIDE;
        vec![
            place(x.start, y.start),
            place(x.end, y.start),
            place(x.end, y.end),
            place(x.start, y.end),
        ]
    }

    fn seen(top_m: &dyn Fn(f64, f64) -> (f32, bool)) -> Option<RoofSeen> {
        let survey =
            survey(&|x, y| (INSIDE[0].contains(&x) && INSIDE[1].contains(&y)).then(|| top_m(x, y)));
        roof_seen(&survey, &ring())
    }

    #[test]
    fn a_flat_roof_is_as_high_as_most_of_it() {
        // With a machine on it.
        let roof = seen(&|x, y| (if x < 34.0 && y < 33.0 { 7.0 } else { 5.0 }, false)).unwrap();
        assert!(!roof.is_pitched && roof.rise_m == 0.0);
        assert!((roof.top_m - 5.0).abs() < 0.05, "{roof:?}");
        assert!(roof.ground_m.unwrap().abs() < 0.05);
    }

    #[test]
    fn a_ridge_from_end_to_end_has_gables_and_one_that_falls_all_ways_has_none() {
        let across = |y: f64| ((4.5 - (y - 34.5).abs()) * 0.5) as f32;
        let gabled = seen(&|_, y| (4.0 + across(y), false)).unwrap();
        assert!(gabled.is_pitched && gabled.is_gabled, "{gabled:?}");
        assert!((gabled.top_m - 6.1).abs() < 0.4 && gabled.rise_m > 1.0);
        let along = |x: f64| ((7.5 - (x - 37.5).abs()) * 0.5) as f32;
        let hipped = seen(&|x, y| (4.0 + across(y).min(along(x)), false)).unwrap();
        assert!(hipped.is_pitched && !hipped.is_gabled, "{hipped:?}");
    }

    #[test]
    fn a_roof_under_a_tree_is_not_seen_and_an_empty_plot_is_as_high_as_its_ground() {
        assert_eq!(seen(&|_, _| (9.0, true)), None);
        let empty = roof_seen(&survey(&|_, _| None), &ring()).unwrap();
        assert!((empty.top_m - empty.ground_m.unwrap()).abs() < 0.05);
    }
}
