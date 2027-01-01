//! Finding single trees in a survey: where each stands, how high it is and how wide its crown.
//!
//! What is soft to the laser and high over the ground is a tree. Seen from above, a tree is a
//! hill of leaves, so the squares are gone through from the highest down: one beside a tree that
//! was found belongs to it, and one beside none is the top of the next.

use crate::sources::usgs::Heights;
use crate::survey::{SQUARE_M, Survey, Window};
use crate::wkb::Position;
use std::collections::HashSet;

/// How much of what the laser met in a square is soft at the least where there is a tree.
const SOFT_LEAST: f32 = 0.3;
/// How high a tree is over the ground at the least and the most, in metres: what is higher is a
/// mast or a bird.
const HEIGHTS_M: std::ops::Range<f32> = 3.0..42.0;
/// How many of the eight squares round one are tree too at the least: a wire has two.
const BESIDE_LEAST: usize = 4;
/// How far apart the tops of two trees are at the least, in metres, and how much more for each
/// metre that they are high.
const APART_M: f64 = 3.0;
const APART_BY_HEIGHT: f64 = 0.2;
/// A crown goes down to this share of the height of its tree, and so far from its top, in metres.
const CROWN_FROM: f32 = 0.35;
const CROWN_MOST_M: f64 = 11.0;
/// The fewest squares that are a crown.
const SQUARES_LEAST: u32 = 3;
/// A palm is so narrow that none of its squares has enough beside it. One is known by standing
/// alone, by being at least so high, in metres, and by covering so many squares, within so many
/// each way: a wire goes on, and a street light is one square.
const PALM_FROM_M: f32 = 12.0;
const PALM_SQUARES: std::ops::RangeInclusive<usize> = 2..=9;
const PALM_ACROSS: i64 = 4;
/// Heights are compared in steps of this many metres.
const STEP_M: f32 = 0.05;
/// Where a tree is looked for that a square belongs to, besides the eight round it.
const FURTHER: [(i64, i64); 12] = [
    (2, 0),
    (-2, 0),
    (0, 2),
    (0, -2),
    (2, 1),
    (2, -1),
    (-2, 1),
    (-2, -1),
    (1, 2),
    (-1, 2),
    (1, -2),
    (-1, -2),
];
/// What belongs to no tree.
const NONE: u32 = 0;

/// A tree of the survey.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Treetop {
    /// The middle of its crown, in degrees.
    pub at: Position,
    /// How high it is over the ground, in metres.
    pub height_m: f32,
    /// How wide its crown is from the middle, in metres, as if it were round.
    pub crown_m: f32,
}

/// A tree while its crown is gathered.
struct Growing {
    top: (i64, i64),
    steps: u16,
    /// How high the highest leaf at its top is.
    highest: u16,
    squares: u32,
    /// How few squares it may have.
    least: u32,
    sum: (i64, i64),
}

fn round_about((x, y): (i64, i64)) -> impl Iterator<Item = (i64, i64)> {
    (-1..=1)
        .flat_map(move |up| (-1..=1).map(move |right| (x + right, y + up)))
        .filter(move |square| *square != (x, y))
}

/// The trees of a survey, over `ground`, in the squares that are `wanted`.
pub fn treetops(
    survey: &Survey,
    ground: &(dyn Heights + Sync),
    wanted: &(dyn Fn((i64, i64)) -> bool + Sync),
) -> Result<Vec<Treetop>, String> {
    let found = survey.parts_at_once(&|part, own| {
        let found = treetops_of_part(part, ground, wanted).into_iter();
        let own = found.filter(|tree| own.contains(survey.square_of(tree.at)));
        own.collect::<Vec<Treetop>>()
    })?;
    let mut trees: Vec<Treetop> = found.into_iter().flatten().collect();
    // In the same order however the survey is cut into parts.
    trees.sort_by(|a, b| {
        let (south, west) = (a.at.1.total_cmp(&b.at.1), a.at.0.total_cmp(&b.at.0));
        south.then(west)
    });
    Ok(trees)
}

/// The trees in what is in memory of a survey.
fn treetops_of_part(
    survey: &Survey,
    ground: &(dyn Heights + Sync),
    wanted: &(dyn Fn((i64, i64)) -> bool + Sync),
) -> Vec<Treetop> {
    let held = survey.held();
    let place = |square: (i64, i64)| held.place(square);
    // How high the leaves are in each square, in steps; 0 where there are none.
    let mut leaves = vec![0_u16; held.count()];
    for square in held.squares() {
        let Some(seen) = survey.at(square).filter(|seen| seen.soft >= SOFT_LEAST) else {
            continue;
        };
        if seen.is_bridge || !wanted(square) {
            continue;
        }
        let at = survey.middle_of(square);
        let over_m = ground.sample(at.1, at.0).map_or(0.0, |it| seen.top_m - it);
        if HEIGHTS_M.contains(&over_m)
            && let Some(leaf) = place(square).and_then(|it| leaves.get_mut(it))
        {
            *leaf = (over_m / STEP_M) as u16;
        }
    }
    let leaf = |square| {
        let leaf = place(square).and_then(|it| leaves.get(it));
        leaf.copied().unwrap_or(0)
    };
    // Twigs make a crown rough, and every twig would be a tree: it is smoothed first.
    let mut smooth = vec![0_u16; leaves.len()];
    // How high it is and then its place, in one number: there are tens of millions.
    let mut order: Vec<u64> = Vec::new();
    for (x, y) in held.squares() {
        let own = leaf((x, y));
        if own == 0 {
            continue;
        }
        let beside = round_about((x, y)).map(leaf).filter(|it| *it > 0);
        let (count, sum) = beside.fold((0, 0), |(count, sum), it| (count + 1, sum + u32::from(it)));
        if count >= BESIDE_LEAST {
            let mean = ((sum + u32::from(own)) / (count as u32 + 1)) as u16;
            let Some(number) = place((x, y)) else {
                continue;
            };
            if let Some(smooth) = smooth.get_mut(number) {
                *smooth = mean;
            }
            order.push(u64::from(mean) << 32 | number as u64);
        }
    }
    let height = |square| {
        let height = place(square).and_then(|it| smooth.get(it));
        height.copied().unwrap_or(0)
    };
    order.sort_unstable_by(|a, b| b.cmp(a));

    let mut belongs = vec![NONE; leaves.len()];
    let mut trees: Vec<Growing> = Vec::new();
    for next in order {
        let steps = (next >> 32) as u16;
        let square = held.square((next & u64::from(u32::MAX)) as usize);
        let (x, y) = square;
        let beside = round_about(square)
            .chain(FURTHER.iter().map(|(dx, dy)| (x + dx, y + dy)))
            .filter_map(|it| belongs.get(place(it)?).copied())
            .filter(|tree| *tree != NONE)
            .filter_map(|tree| Some((tree, trees.get(tree as usize - 1)?)))
            .map(|(tree, grown)| {
                let (dx, dy) = (grown.top.0 - x, grown.top.1 - y);
                ((dx as f64).hypot(dy as f64) * SQUARE_M, tree, grown.steps)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let tree = match beside {
            Some((far_m, tree, top)) => {
                let is_low = f32::from(steps) < f32::from(top) * CROWN_FROM;
                let apart_m = APART_M + APART_BY_HEIGHT * f64::from(f32::from(steps) * STEP_M);
                // A square that rises over those round it, far enough from the top, is another.
                let is_top = far_m > apart_m && round_about(square).all(|it| height(it) <= steps);
                if is_top {
                    None
                } else if is_low || far_m > CROWN_MOST_M {
                    continue;
                } else {
                    Some(tree)
                }
            }
            None => None,
        };
        let tree = tree.unwrap_or_else(|| {
            trees.push(Growing {
                top: square,
                steps,
                highest: leaf(square),
                squares: 0,
                least: SQUARES_LEAST,
                sum: (0, 0),
            });
            trees.len() as u32
        });
        if let Some(belongs) = place(square).and_then(|it| belongs.get_mut(it)) {
            *belongs = tree;
        }
        if let Some(grown) = trees.get_mut(tree as usize - 1) {
            grown.squares += 1;
            grown.sum = (grown.sum.0 + x, grown.sum.1 + y);
        }
    }
    give_up_small(&trees, &mut belongs);
    let in_tree = |square| {
        let tree = place(square).and_then(|it| belongs.get(it));
        tree.is_some_and(|tree| *tree != NONE)
    };
    let palms = alone(&leaves, &held, &in_tree);
    trees.extend(palms.iter().map(|squares| {
        let highest = squares.iter().map(|it| leaf(*it)).max().unwrap_or(0);
        Growing {
            top: squares.first().copied().unwrap_or_default(),
            steps: highest,
            highest,
            squares: squares.len() as u32,
            least: 1,
            sum: squares
                .iter()
                .fold((0, 0), |sum, it| (sum.0 + it.0, sum.1 + it.1)),
        }
    }));
    let grown = trees.iter().filter(|it| it.squares >= it.least);
    grown
        .map(|tree| {
            let count = i64::from(tree.squares);
            let area_m2 = f64::from(tree.squares) * SQUARE_M * SQUARE_M;
            Treetop {
                at: survey.middle_of((tree.sum.0 / count, tree.sum.1 / count)),
                height_m: f32::from(tree.highest) * STEP_M,
                crown_m: (area_m2 / std::f64::consts::PI).sqrt() as f32,
            }
        })
        .collect()
}

/// Takes the squares from trees that are too small to be one.
fn give_up_small(trees: &[Growing], belongs: &mut [u32]) {
    for tree in belongs.iter_mut().filter(|tree| **tree != NONE) {
        let squares = trees.get(*tree as usize - 1).map_or(0, |it| it.squares);
        if squares < SQUARES_LEAST {
            *tree = NONE;
        }
    }
}

/// The squares of each narrow tree that stands alone, out of the heights of leaves in steps.
/// `in_tree` says which squares are of wider trees.
fn alone(
    leaves: &[u16],
    held: &Window,
    in_tree: &dyn Fn((i64, i64)) -> bool,
) -> Vec<Vec<(i64, i64)>> {
    let leaf = |square: (i64, i64)| {
        let leaf = held.place(square).and_then(|place| leaves.get(place));
        leaf.copied().unwrap_or(0)
    };
    let mut seen: HashSet<(i64, i64)> = HashSet::new();
    let mut palms = Vec::new();
    for first in held.squares() {
        if f32::from(leaf(first)) * STEP_M < PALM_FROM_M || in_tree(first) || !seen.insert(first) {
            continue;
        }
        let (mut squares, mut next, mut is_alone) = (Vec::new(), vec![first], true);
        while let Some(square) = next.pop() {
            squares.push(square);
            let further = FURTHER
                .iter()
                .map(|(dx, dy)| (square.0 + dx, square.1 + dy));
            let beside = round_about(square).chain(further);
            for beside in beside.filter(|it| leaf(*it) > 0) {
                is_alone &= !in_tree(beside);
                if is_alone && seen.insert(beside) {
                    next.push(beside);
                }
            }
        }
        let across = |of: fn(&(i64, i64)) -> i64| {
            let (least, most) = squares
                .iter()
                .map(of)
                .fold((i64::MAX, i64::MIN), |it, at| (it.0.min(at), it.1.max(at)));
            most - least + 1
        };
        if is_alone
            && PALM_SQUARES.contains(&squares.len())
            && across(|it| it.0).max(across(|it| it.1)) <= PALM_ACROSS
        {
            palms.push(squares);
        }
    }
    palms
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survey::made_up::{Flat, place, survey};

    /// How high a round crown is at a place, if it reaches there.
    fn crown(at: (f64, f64), middle: (f64, f64), high_m: f64, wide_m: f64) -> Option<(f32, bool)> {
        let from = (at.0 - middle.0).hypot(at.1 - middle.1) / wide_m;
        (from < 1.0).then_some(((high_m * (1.0 - 0.5 * from * from)) as f32, true))
    }

    #[test]
    fn two_trees_side_by_side_are_two_as_high_and_wide_as_they_are() {
        let survey = survey(&|x, y| {
            let one = crown((x, y), (30.0, 40.0), 12.0, 5.0);
            one.or(crown((x, y), (41.0, 40.0), 8.0, 4.5))
        });
        let mut found = treetops(&survey, &Flat, &|_| true).unwrap();
        found.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
        assert_eq!(found.len(), 2, "{found:?}");
        for (tree, (east, high, wide)) in found.iter().zip([(30.0, 12.0, 5.0), (41.0, 8.0, 4.5)]) {
            let middle = place(east, 40.0);
            let off = survey.square_of(tree.at).0 - survey.square_of(middle).0;
            assert!(off.abs() <= 1, "{tree:?}");
            assert!((tree.height_m - high).abs() < 1.5, "{tree:?}");
            assert!((tree.crown_m - wide).abs() < 1.5, "{tree:?}");
        }
    }

    #[test]
    fn a_palm_is_a_tree_however_narrow_and_a_street_light_is_none() {
        let stands = |x: f64, y: f64| {
            let is_light = (70.0..71.0).contains(&x) && (40.0..41.0).contains(&y);
            let palm = crown((x, y), (30.0, 40.0), 22.0, 1.9);
            palm.or(is_light.then_some((11.0, true)))
        };
        let found = treetops(&survey(&stands), &Flat, &|_| true).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!((found[0].height_m - 22.0).abs() < 1.5 && found[0].crown_m < 2.8);
    }

    #[test]
    fn roofs_wires_and_bushes_are_no_trees() {
        let stands = |x: f64, y: f64| {
            let is_roof = (10.0..22.0).contains(&x) && (10.0..20.0).contains(&y);
            let is_wire = (50.0..50.8).contains(&x);
            let is_bush = (70.0..76.0).contains(&x) && (30.0..36.0).contains(&y);
            match (is_roof, is_wire, is_bush) {
                (true, _, _) => Some((6.0, false)),
                (_, true, _) => Some((9.0, true)),
                (_, _, true) => Some((1.5, true)),
                _ => None,
            }
        };
        assert_eq!(treetops(&survey(&stands), &Flat, &|_| true).unwrap(), []);
    }
}
