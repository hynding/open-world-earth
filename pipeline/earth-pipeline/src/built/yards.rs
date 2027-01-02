//! The ground round buildings, in the picture of the ground.
//!
//! A pixel of the source is as wide as a house, so it mixes roofs, crowns of trees and
//! shadows, and between houses the ground comes out brown. Roofs and trees are built, so what
//! is wanted there is the ground alone: lawns, dry gardens and paving. Which one a building
//! has is ours, the same in every tile and every time.

use super::{Metric, Position, Row, Shape, chance, inside, seed_of, shape, text};
use ow_geo::TileId;
use std::collections::HashMap;

/// The level whose pictures the yards are drawn for, and how many pixels one of those has
/// along each side. Coarser ones are made from them.
const LEVEL: u8 = 15;
const SIDE: i64 = crate::build::IMAGERY_SIZE as i64;
/// The coarsest level that has them: from further off nobody sees them.
const FROM_LEVEL: u8 = 13;
/// How far from its walls the ground is a house's, and how far that of a larger building is
/// its own, in metres.
const HOUSE_YARD_M: f64 = 13.0;
const BLOCK_YARD_M: f64 = 16.0;
/// Up to how much ground a building covers it is a house, in square metres, and from how much
/// on it is left alone.
const HOUSE_M2: f64 = 450.0;
const MOST_M2: f64 = 20_000.0;
/// How far from its walls ground that the source shows bare is still a building's lot, in metres.
const LOT_M: f64 = 45.0;
/// The most of the ground a lot hides out there, of [`WHOLE`]. Less than a yard does, so that
/// near walls the yard wins.
const LOT_MOST: u8 = 12;
/// How much greener than red and blue the source is where the ground is bare, and from where on
/// something grows on it, 0 to 255.
const GROWS: (f32, f32) = (5.0, 14.0);
/// How much bluer than red the source begins to be where there is water, and from where on it is
/// surely that, 0 to 255.
const WATER: (f32, f32) = (0.0, 12.0);
/// How far beyond that the yard goes over into what the source shows, in metres.
const FADES_M: f64 = 6.0;
/// The most a yard hides of the source, as a share, and the most by the sea where the source is
/// as bright as sand, from this much on, 0 to 255.
const HIDES: f32 = 0.78;
const HIDES_BRIGHT: f32 = 0.3;
const BRIGHT: (f32, f32) = (150.0, 185.0);
/// Up to how high above the sea bright ground is sand, and from where on it is none, in metres.
/// Higher up it is a pale roof that the source mixes with the ground beside it.
const SAND_M: (f32, f32) = (6.0, 9.0);
/// From how much on, as metres up to a metre along, a slope between buildings is planted so that
/// it holds, and from where on wholly.
const STEEP: (f32, f32) = (0.3, 0.55);
/// What it is planted with, as sRGB.
const GROUND_COVER: [f32; 3] = [88.0, 100.0, 58.0];
/// How much lighter or darker one pixel is than the next at most, as a share.
const UNEVEN: f32 = 0.08;

/// What the ground of a yard looks like, as sRGB: lawns, ground cover and dry gardens for
/// houses, and paving and planted beds for larger buildings.
const GROUNDS: [[f32; 3]; 14] = [
    [98.0, 118.0, 62.0],
    [108.0, 124.0, 70.0],
    [90.0, 110.0, 60.0],
    [84.0, 102.0, 58.0],
    [166.0, 150.0, 120.0],
    [134.0, 118.0, 90.0],
    [152.0, 147.0, 138.0],
    [140.0, 137.0, 130.0],
    [96.0, 108.0, 68.0],
    [152.0, 147.0, 138.0],
    [130.0, 127.0, 121.0],
    [100.0, 118.0, 66.0],
    [118.0, 120.0, 78.0],
    [196.0, 178.0, 146.0],
];
/// The ground of a beach, which is nobody's yard: sand, wherever the source does not show it for
/// the shadow of a pier or the roofs of what stands there.
const SAND: u8 = 13;
/// How far round a pier the shore is sand, in steps no wider than a pier, in metres.
const BY_A_PIER_M: [f64; 3] = [15.0, 30.0, 45.0];
/// From which on the grounds are those of lots, which only cover what is bare in the source.
const LOTS_FROM: u8 = 9;
/// The lots of houses, and of larger buildings, by how often each is met.
const LOTS_OF_HOUSES: [u8; 4] = [11, 11, 12, 12];
const LOTS_OF_BLOCKS: [u8; 5] = [9, 10, 10, 11, 12];
/// The grounds of houses, and of larger buildings, by how often each is met.
const OF_HOUSES: [u8; 10] = [0, 0, 1, 1, 2, 2, 3, 4, 5, 6];
const OF_BLOCKS: [u8; 6] = [6, 6, 7, 7, 8, 4];

/// The most of a yard a pixel can hold: what is kept for each is which ground it is, in the
/// upper four bits, and how much of it, in the lower four.
const WHOLE: u8 = 15;
/// How many buildings each thread works out the yards of at once.
const AT_ONCE: usize = 2_000;

/// How the ground of a pixel lies.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lie {
    /// How high it is above the sea, in metres.
    pub height_m: f32,
    /// How steep it is, as metres up to a metre along.
    pub rises: f32,
}

/// How far a value is from the first of two to the second, 0 to 1.
fn between(value: f32, (from, to): (f32, f32)) -> f32 {
    ((value - from) / (to - from)).clamp(0.0, 1.0)
}

/// Which pixels of the ground are in whose yard.
#[derive(Debug, Default)]
pub struct Yards {
    tiles: HashMap<(i64, i64), Box<[u8]>>,
    buildings: usize,
    beaches: usize,
}

/// How many pixels there are to a degree.
fn pixels_per_degree() -> f64 {
    ((1_i64 << LEVEL) * SIDE) as f64 / 180.0
}

/// How far a place is from the side between `a` and `b`, in square metres, all given in metres.
fn from_side_m2(a: (f64, f64), b: (f64, f64), at: (f64, f64)) -> f64 {
    let way = (b.0 - a.0, b.1 - a.1);
    let to = (at.0 - a.0, at.1 - a.1);
    let square = (way.0 * way.0 + way.1 * way.1).max(1e-9);
    let share = ((to.0 * way.0 + to.1 * way.1) / square).clamp(0.0, 1.0);
    let (east, north) = (way.0 * share - to.0, way.1 * share - to.1);
    east * east + north * north
}

/// How far a place is from the side between `a` and `b`, in metres, all given in metres.
pub(super) fn from_side_m(a: (f64, f64), b: (f64, f64), at: (f64, f64)) -> f64 {
    from_side_m2(a, b, at).sqrt()
}

/// How far a place is from an outline, in metres, both given in metres.
fn from_outline_m(outline: &[(f64, f64)], at: (f64, f64)) -> f64 {
    outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(a, b)| from_side_m2(*a, *b, at))
        .fold(f64::INFINITY, f64::min)
        .sqrt()
}

/// Pixels, each with what is kept for it.
type Pixels = Vec<((i64, i64), u8)>;

/// The yards of a building as the source has it, one for each of its parts.
fn yards_of(building: &Row) -> Vec<Pixels> {
    let Some(Shape::Areas(areas)) = shape(building) else {
        return Vec::new();
    };
    let outlines = areas.iter().filter_map(|rings| rings.first());
    outlines.filter_map(|outline| yard_of(outline)).collect()
}

/// The pixels of a building's yard, if it is a building.
fn yard_of(outline: &[Position]) -> Option<Pixels> {
    let first = outline.first().copied()?;
    let metric = Metric::at(first);
    let corners: Vec<(f64, f64)> = outline.iter().map(|at| metric.metres(*at)).collect();
    let area_m2 = ow_built::signed_area_m2(&corners).abs();
    if area_m2.is_nan() || area_m2 <= 0.0 {
        return None;
    }
    let draw = chance(seed_of(first), 0x7961_7264);
    let pick = |of: &[u8]| of.get((draw * of.len() as f64) as usize).copied();
    let (ground, wide_m, lot) = if area_m2 < HOUSE_M2 {
        (pick(&OF_HOUSES), HOUSE_YARD_M, pick(&LOTS_OF_HOUSES))
    } else if area_m2 <= MOST_M2 {
        (pick(&OF_BLOCKS), BLOCK_YARD_M, pick(&LOTS_OF_BLOCKS))
    } else {
        (None, 0.0, pick(&LOTS_OF_BLOCKS))
    };
    let lot = lot?;
    let mut pixels = Vec::new();
    let reach_m = LOT_M + FADES_M;
    let scale = pixels_per_degree();
    let pixel = |at: Position| ((at.0 + 180.0) * scale, (at.1 + 90.0) * scale);
    let bound = |pick: fn(f64, f64) -> f64, from: f64, sign: f64| {
        let place = |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(from, pick);
        pixel(metric.position((
            place(|at| at.0) + sign * reach_m,
            place(|at| at.1) + sign * reach_m,
        )))
    };
    let low = bound(f64::min, f64::INFINITY, -1.0);
    let high = bound(f64::max, f64::NEG_INFINITY, 1.0);
    for row in low.1.floor() as i64..=high.1.floor() as i64 {
        for column in low.0.floor() as i64..=high.0.floor() as i64 {
            let at = (
                (column as f64 + 0.5) / scale - 180.0,
                (row as f64 + 0.5) / scale - 90.0,
            );
            let far_m = if inside(outline, at) {
                0.0
            } else {
                from_outline_m(&corners, metric.metres(at))
            };
            let within = |wide_m: f64, most: u8| {
                let share = ((wide_m + FADES_M - far_m) / FADES_M).clamp(0.0, 1.0);
                (share * f64::from(most)).round() as u8
            };
            for (ground, share) in [
                (Some(lot), within(LOT_M, LOT_MOST)),
                (ground, within(wide_m, WHOLE)),
            ] {
                if let Some(ground) = ground.filter(|_| share > 0) {
                    pixels.push(((column, row), ground << 4 | share));
                }
            }
        }
    }
    Some(pixels)
}

impl Yards {
    /// Adds the yards of buildings as the source has them.
    pub fn add(&mut self, buildings: &[Row]) {
        // They are worked out side by side and kept in their order, for where two are as deep
        // the first stays. Only so many at once, which is what fits in memory for a city.
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        for some in buildings.chunks(threads * AT_ONCE) {
            let yards: Vec<Vec<Pixels>> = std::thread::scope(|scope| {
                let parts: Vec<_> = some
                    .chunks(AT_ONCE)
                    .map(|part| scope.spawn(|| part.iter().flat_map(yards_of).collect()))
                    .collect();
                let done = parts.into_iter().map(|part| part.join());
                done.map(|part| part.unwrap_or_else(|gone| std::panic::resume_unwind(gone)))
                    .collect()
            });
            for yard in yards.into_iter().flatten() {
                self.buildings += 1;
                for (at, kept) in yard {
                    self.keep(at, kept);
                }
            }
        }
    }

    /// Takes the beaches of the source out of the yards. Call after the buildings are added.
    pub fn add_beaches(&mut self, land: &[Row]) {
        for row in land {
            if !matches!(text(row, "class"), Some("beach" | "sand")) {
                continue;
            }
            if let Some(Shape::Areas(areas)) = shape(row) {
                // The source cuts piers, car parks and buildings out of a beach, and there is sand
                // below and between them: only the outline counts.
                for outline in areas.iter().filter_map(|rings| rings.first()) {
                    self.beaches += 1;
                    self.cover_with_sand(outline);
                }
            }
        }
    }

    /// Takes the shore round the piers of the source out of the yards, which its beaches leave
    /// open: what stands on a pier has no lawn below it. Call after the buildings are added.
    pub fn add_piers(&mut self, infrastructure: &[Row]) {
        for row in infrastructure {
            if text(row, "class") != Some("pier") {
                continue;
            }
            let Some(Shape::Areas(areas)) = shape(row) else {
                continue;
            };
            for outline in areas.iter().filter_map(|rings| rings.first()) {
                self.cover_round(outline);
            }
        }
    }

    /// Makes sand of what is within a closed line or near it.
    fn cover_round(&mut self, outline: &[Position]) {
        let Some(first) = outline.first() else {
            return;
        };
        self.cover_with_sand(outline);
        let metric = Metric::at(*first);
        for away_m in BY_A_PIER_M {
            for turn in 0..8 {
                let (north, east) = (f64::from(turn) * std::f64::consts::FRAC_PI_4).sin_cos();
                let moved: Vec<Position> = outline
                    .iter()
                    .map(|at| {
                        let at = metric.metres(*at);
                        metric.position((at.0 + east * away_m, at.1 + north * away_m))
                    })
                    .collect();
                self.cover_with_sand(&moved);
            }
        }
    }

    /// How many beaches there are.
    pub fn beaches(&self) -> usize {
        self.beaches
    }

    /// Makes every pixel sand whose middle is within a closed line.
    fn cover_with_sand(&mut self, outline: &[Position]) {
        let scale = pixels_per_degree();
        let next = outline.iter().cycle().skip(1);
        let sides: Vec<[Position; 2]> = outline
            .iter()
            .zip(next)
            .map(|(a, b)| [a, b].map(|at| ((at.0 + 180.0) * scale, (at.1 + 90.0) * scale)))
            .collect();
        let ends = sides.iter().map(|[a, _]| a.1);
        let (low, high) = ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| {
            (low.min(at), high.max(at))
        });
        for row in low.floor() as i64..=high.floor() as i64 {
            let middle = row as f64 + 0.5;
            let mut crossed: Vec<f64> = sides
                .iter()
                .filter(|[a, b]| (a.1 > middle) != (b.1 > middle))
                .map(|[a, b]| a.0 + (b.0 - a.0) * (middle - a.1) / (b.1 - a.1))
                .collect();
            crossed.sort_by(f64::total_cmp);
            for span in crossed.as_chunks::<2>().0 {
                for column in (span[0] - 0.5).ceil() as i64..=(span[1] - 0.5).floor() as i64 {
                    if let Some(kept) = self.pixel_at((column, row)) {
                        *kept = SAND << 4 | WHOLE;
                    }
                }
            }
        }
    }

    /// How many buildings have one.
    pub fn len(&self) -> usize {
        self.buildings
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.buildings == 0
    }

    /// Gives a pixel to a yard unless it is deeper in another already.
    fn keep(&mut self, at: (i64, i64), yard: u8) {
        if let Some(kept) = self.pixel_at(at)
            && *kept & WHOLE < yard & WHOLE
        {
            *kept = yard;
        }
    }

    /// What is kept for a pixel.
    fn pixel_at(&mut self, (column, row): (i64, i64)) -> Option<&mut u8> {
        let tile = self
            .tiles
            .entry((column.div_euclid(SIDE), row.div_euclid(SIDE)))
            .or_insert_with(|| vec![0; (SIDE * SIDE) as usize].into_boxed_slice());
        let place = row.rem_euclid(SIDE) * SIDE + column.rem_euclid(SIDE);
        tile.get_mut(place as usize)
    }

    /// Whether any yard is in the picture of a tile.
    pub fn is_in(&self, id: TileId) -> bool {
        let Some(finer) = LEVEL.checked_sub(id.level) else {
            return false;
        };
        if id.level < FROM_LEVEL {
            return false;
        }
        let (x, y) = (i64::from(id.x) << finer, i64::from(id.y) << finer);
        let count = 1_i64 << finer;
        (0..count)
            .any(|row| (0..count).any(|column| self.tiles.contains_key(&(x + column, y + row))))
    }

    /// The colour of the ground in a pixel of a tile's picture, `column` from the west and
    /// `row` from the south, where the source has the colour `photo`, both 0 to 255.
    pub fn over(
        &self,
        id: TileId,
        (column, row): (i64, i64),
        photo: [f32; 3],
        lie: Lie,
    ) -> [f32; 3] {
        let Some(finer) = LEVEL.checked_sub(id.level) else {
            return photo;
        };
        let each = 1_i64 << finer;
        let first = (
            (i64::from(id.x) * SIDE + column) * each,
            (i64::from(id.y) * SIDE + row) * each,
        );
        let mut sum = [0.0_f32; 3];
        for row in first.1..first.1 + each {
            for column in first.0..first.0 + each {
                let color = self.pixel((column, row), photo, lie);
                for (sum, color) in sum.iter_mut().zip(color) {
                    *sum += color;
                }
            }
        }
        sum.map(|sum| sum / (each * each) as f32)
    }

    fn pixel(&self, (column, row): (i64, i64), photo: [f32; 3], lie: Lie) -> [f32; 3] {
        let place = row.rem_euclid(SIDE) * SIDE + column.rem_euclid(SIDE);
        let yard = self
            .tiles
            .get(&(column.div_euclid(SIDE), row.div_euclid(SIDE)))
            .and_then(|tile| tile.get(place as usize))
            .copied()
            .unwrap_or(0);
        let Some(ground) = GROUNDS
            .get(usize::from(yard >> 4))
            .filter(|_| yard & WHOLE > 0)
        else {
            return photo;
        };
        let bright = photo.iter().sum::<f32>() / 3.0;
        let sand = between(bright, BRIGHT) * (1.0 - between(lie.height_m, SAND_M));
        let is_beach = yard >> 4 == SAND;
        let planted = f32::from(u8::from(!is_beach)) * between(lie.rises, STEEP);
        let hides = if is_beach {
            (1.0 - between(bright, BRIGHT)) * (1.0 - between(lie.height_m, SAND_M))
        } else {
            HIDES + (HIDES_BRIGHT - HIDES) * sand
        };
        let bare = if yard >> 4 >= LOTS_FROM {
            let grows = between(photo[1] - (photo[0] + photo[2]) * 0.5, GROWS);
            (1.0 - grows) * (1.0 - between(photo[2] - photo[0], WATER))
        } else {
            1.0
        };
        let share = f32::from(yard & WHOLE) / f32::from(WHOLE) * hides * bare;
        let seed = (column as u64) << 32 ^ row as u64;
        let uneven = 1.0 + UNEVEN * (chance(seed, 0x6c61_776e) as f32 * 2.0 - 1.0);
        std::array::from_fn(|i| {
            let ground = ground[i] + (GROUND_COVER[i] - ground[i]) * planted;
            photo[i] + (ground * uneven - photo[i]) * share
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BROWN: [f32; 3] = [70.0, 58.0, 46.0];
    /// Level ground by the sea.
    const FLAT: Lie = Lie {
        height_m: 3.0,
        rises: 0.0,
    };

    #[test]
    fn a_beach_is_sand_under_a_pier_and_green_where_something_grows() {
        let (mut yards, id, middle) = yard();
        let metric = Metric::at(middle);
        let ring = [(-30.0, -40.0), (30.0, -40.0), (30.0, 0.0), (-30.0, 0.0)];
        yards.cover_with_sand(&ring.map(|at| metric.position(at)));
        let at = |east_m: f64, north_m: f64, photo: [f32; 3]| {
            let bounds = id.bounds();
            let at = metric.position((east_m, north_m));
            let share = |at: f64, from: f64, to: f64| {
                ((at.to_radians() - from) / (to - from) * SIDE as f64) as i64
            };
            let pixel = (
                share(at.0, bounds.west_rad, bounds.east_rad),
                share(at.1, bounds.south_rad, bounds.north_rad),
            );
            yards.over(id, pixel, photo, FLAT)
        };
        let shadow = [62.0, 60.0, 60.0];
        let [red, green, blue] = at(-15.0, -20.0, shadow);
        assert!(
            red > 170.0 && red > green && green > blue,
            "{red} {green} {blue}"
        );
        // Nor is there a lawn by a pier.
        let (mut by_pier, ..) = yard();
        let pier = [(30.0, 0.0), (90.0, 0.0), (90.0, 20.0), (30.0, 20.0)];
        by_pier.cover_round(&pier.map(|at| metric.position(at)));
        assert!(by_pier.over(id, (128, 128), shadow, FLAT)[0] > 170.0);
        // Sand that the source shows is left as it is, and so are bushes on the dunes.
        assert_eq!(
            at(-15.0, -20.0, [215.0, 200.0, 180.0]),
            [215.0, 200.0, 180.0]
        );
        assert_eq!(at(-15.0, -20.0, [70.0, 100.0, 60.0]), [70.0, 100.0, 60.0]);
        // The land behind it is not sand.
        assert!(at(-15.0, 9.0, shadow)[0] < 160.0);
    }

    /// A house 12 m by 10 m in the middle of a tile.
    fn yard() -> (Yards, TileId, Position) {
        let id = TileId::containing(LEVEL, 34.04_f64.to_radians(), -118.52_f64.to_radians());
        let bounds = id.bounds();
        let middle = (
            f64::midpoint(bounds.west_rad, bounds.east_rad).to_degrees(),
            f64::midpoint(bounds.south_rad, bounds.north_rad).to_degrees(),
        );
        let metric = Metric::at(middle);
        let outline: Vec<Position> = [(-6.0, -5.0), (6.0, -5.0), (6.0, 5.0), (-6.0, 5.0)]
            .map(|at| metric.position(at))
            .to_vec();
        let mut yards = Yards::default();
        yards.buildings += 1;
        for (at, kept) in yard_of(&outline).unwrap() {
            yards.keep(at, kept);
        }
        (yards, id, middle)
    }

    #[test]
    fn the_ground_beside_a_house_is_its_yard_and_farther_off_is_as_it_was() {
        let (yards, id, _) = yard();
        assert_eq!(yards.len(), 1);
        assert!(yards.is_in(id));
        let beside = yards.over(id, (128, 130), BROWN, FLAT);
        let apart: f32 = (0..3).map(|i| (beside[i] - BROWN[i]).abs()).sum();
        assert!(apart > 40.0, "{beside:?}");
        assert_eq!(yards.over(id, (128, 158), BROWN, FLAT), BROWN);
        // Sand stays sand for the most part.
        let sand = [214.0, 200.0, 176.0];
        let on_sand = yards.over(id, (128, 130), sand, FLAT);
        assert!((0..3).all(|i| (on_sand[i] - sand[i]).abs() < 0.35 * sand[i]));
    }

    #[test]
    fn a_lot_covers_what_is_bare_and_leaves_what_grows() {
        let (yards, id, _) = yard();
        let grass = [70.0, 88.0, 44.0];
        let on = |photo| yards.over(id, (128, 140), photo, FLAT);
        assert!(on(BROWN)[1] > BROWN[1] + 15.0, "{:?}", on(BROWN));
        assert_eq!(on(grass), grass);
        let pond = [40.0, 62.0, 78.0];
        assert_eq!(on(pond), pond);
    }

    #[test]
    fn pale_ground_on_a_hill_is_no_sand_and_a_steep_yard_is_planted() {
        let (yards, id, _) = yard();
        let pale = [214.0, 200.0, 176.0];
        let on = |height_m, rises| yards.over(id, (128, 130), pale, Lie { height_m, rises });
        let (low, high, steep) = (on(3.0, 0.0), on(40.0, 0.0), on(40.0, 0.8));
        assert!(high[0] < low[0] - 20.0, "{low:?} {high:?}");
        assert!(steep[1] > steep[0], "{steep:?}");
    }

    #[test]
    fn a_coarser_picture_has_the_mean_of_the_finer_ones() {
        let (yards, id, middle) = yard();
        let above = TileId::containing(LEVEL - 1, middle.1.to_radians(), middle.0.to_radians());
        assert!(yards.is_in(above));
        let half = |fine: i64, of: u32| (i64::from(of) % 2 * SIDE + fine) / 2;
        let place = (half(128, id.x), half(130, id.y));
        let coarse = yards.over(above, place, BROWN, FLAT);
        let mut mean = [0.0; 3];
        for (column, row) in [(128, 130), (129, 130), (128, 131), (129, 131)] {
            let fine = yards.over(id, (column, row), BROWN, FLAT);
            for (mean, fine) in mean.iter_mut().zip(fine) {
                *mean += fine / 4.0;
            }
        }
        assert!((0..3).all(|i| (coarse[i] - mean[i]).abs() < 0.1));
        let far = TileId::containing(FROM_LEVEL - 1, middle.1.to_radians(), middle.0.to_radians());
        assert!(!yards.is_in(far));
    }
}
