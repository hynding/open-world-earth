//! Comparing what was built with what was measured and photographed: how much of the town is as
//! the real place is, and where it is not.

use crate::forgotten::{CROWN, Cover, NEAR_ROOF, ROOF, forgotten, patch_m2};
use crate::roofs::{at_share, roof_seen};
use crate::seafloor::SEA_AT_OR_BELOW_M;
use crate::sources::sentinel2::Mosaic;
use crate::sources::usgs::Heights;
use crate::survey::{SQUARE_M, Survey, Window};
use crate::wkb::Position;
use earth_codec_image::RgbImage;
use ow_built::{Building, BuiltTile, RoadKind, Roof};
use ow_geo::MEAN_RADIUS_M;
use std::collections::HashMap;

/// A building is out if its top is further from the measured one than this, in metres.
const TOP_OUT_M: f32 = 2.0;
/// One is not there if what was measured is less than this over the ground, in metres.
const STANDS_LEAST_M: f32 = 1.2;
/// How high trees are over the ground, in metres: what is higher is a mast or a bird.
const TREES_M: std::ops::Range<f32> = 3.0..45.0;
/// The steps in which the cover of trees is compared, in squares of the survey: some 50 m.
const COVER_SQUARES: i64 = 33;
/// How high the trees of a block are: as high as this share of their leaves.
const HIGH_AT: f64 = 0.95;

/// Ground is looked at in every third square each way.
const GROUND_STEP: i64 = 3;
/// The shore is what was measured lower than this, and what is higher than this is dry, in
/// metres above the sea: waves run up between.
const SHORE_M: f32 = 4.0;
const DRY_M: f32 = 1.5;
/// The ground is told apart to so many steps in a metre, up to so many metres.
const OFF_STEPS: f32 = 1_000.0;
const OFF_MOST_M: f32 = 200.0;
/// A roof from so many square metres on fills a dot of the picture.
const LARGE_ROOF_M2: f64 = 400.0;
/// By how much of 255 its red, green or blue may be off.
const COLOUR_OUT: f32 = 40.0;

/// How far the town is from what was measured.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Comparison {
    /// Buildings whose roof was seen well enough to compare.
    pub compared: usize,
    /// How far off their tops are: the middle one, in metres.
    pub top_off_m: f32,
    /// The share of buildings whose top is out.
    pub tops_out: f64,
    /// The share of pitched roofs that are flat here.
    pub pitched_drawn_flat: f64,
    /// The share of flat roofs that are pitched here.
    pub flat_drawn_pitched: f64,
    /// The share of all roofs of which either is so.
    pub roofs_wrong: f64,
    /// Buildings where nothing stands.
    pub nothing_there: usize,
    /// Roofs that no building is under.
    pub forgotten: usize,
    /// Their area together, in square metres.
    pub forgotten_m2: f64,
    /// How much of the town trees cover, as measured.
    pub cover_measured: f64,
    /// The same as built.
    pub cover_built: f64,
    /// How far the cover is off from one block to the next, as a share of the ground.
    pub cover_off: f64,
    /// How high the tree of a middling block is, as measured, in metres.
    pub trees_measured_m: f32,
    /// The same as built.
    pub trees_built_m: f32,
    /// How far off the ground is where it was measured: the middle one, in metres.
    pub ground_off_m: f32,
    /// The share of it that is out.
    pub ground_out: f64,
    /// What was measured as water and is drawn as land, in square metres.
    pub sea_drawn_land_m2: f64,
    /// What was measured as land and is drawn as sea, in square metres.
    pub land_drawn_sea_m2: f64,
    /// The share of the shore of which either is so.
    pub shore_out: f64,
    /// Large roofs whose colour was compared with the picture.
    pub colours_compared: usize,
    /// The share of them that have another colour.
    pub colours_out: f64,
}

/// What stands out in the comparison, for a list and a picture.
#[derive(Debug, Clone, Default)]
pub struct Findings {
    /// Each building out of place: where, by how much its top is off, in metres.
    pub tops: Vec<(Position, f32)>,
    /// Where nothing stands.
    pub absent: Vec<Position>,
    /// Roofs without a building: where, and how large, in square metres.
    pub forgotten: Vec<(Position, f64)>,
    /// The squares of each roof without a building.
    pub patches: Vec<Vec<(i64, i64)>>,
}

fn ring_of(building: &Building) -> Vec<Position> {
    let corners = building.footprint.iter();
    corners
        .map(|at| (at.longitude_deg, at.latitude_deg))
        .collect()
}

/// What of the town covers the squares that are in memory of a survey.
fn cover_of(tiles: &[BuiltTile], survey: &Survey) -> Cover {
    let mut cover = Cover::new(survey);
    for tile in tiles {
        for building in &tile.buildings {
            let ring = ring_of(building);
            if cover.reaches(survey, &ring) {
                cover.add_roof(survey, &ring);
            }
        }
        for tree in &tile.trees {
            let at = survey.square_of((tree.point.longitude_deg, tree.point.latitude_deg));
            cover.mark_round(at, f64::from(tree.crown_radius_m), CROWN);
        }
        for road in tile.roads.iter().filter(|it| it.kind != RoadKind::Path) {
            let points = road.points.iter();
            let line: Vec<Position> = points
                .map(|at| (at.point.longitude_deg, at.point.latitude_deg))
                .collect();
            if cover.reaches(survey, &line) {
                cover.add_road(survey, &line, f64::from(road.width_m) / 2.0);
            }
        }
    }
    cover
}

/// Compares the finest tiles of a town with what was measured and photographed. `ground` is what
/// it stands on, and `bed` is the same with the floor of the sea.
pub fn compare(
    tiles: &[BuiltTile],
    survey: &Survey,
    (ground, bed): (&(dyn Heights + Sync), &(dyn Heights + Sync)),
    scene: &Mosaic,
) -> Result<(Comparison, Findings), String> {
    let (mut comparison, mut findings) = (Comparison::default(), Findings::default());
    let (mut offs, mut pitched, mut flat) = (Vec::new(), [0_usize; 2], [0_usize; 2]);
    let buildings = tiles.iter().flat_map(|tile| &tile.buildings);
    for building in buildings.filter(|it| it.roof != Roof::Deck) {
        let ring = ring_of(building);
        let Some(seen) = roof_seen(survey, &ring) else {
            continue;
        };
        let middle = crate::built::middle_of(&ring);
        if seen
            .ground_m
            .is_some_and(|ground| seen.top_m - ground < STANDS_LEAST_M)
        {
            comparison.nothing_there += 1;
            findings.absent.push(middle);
            continue;
        }
        let is_flat = building.roof == Roof::Flat;
        let rise_m = if is_flat { 0.0 } else { building.roof_height_m };
        let off_m = building.base_m + building.height_m + rise_m - seen.top_m;
        offs.push(off_m.abs());
        if off_m.abs() > TOP_OUT_M {
            findings.tops.push((middle, off_m));
        }
        let counted = if seen.is_pitched {
            &mut pitched
        } else {
            &mut flat
        };
        counted[0] += 1;
        counted[1] += usize::from(is_flat == seen.is_pitched);
    }
    let share = |[of, wrong]: [usize; 2]| wrong as f64 / of.max(1) as f64;
    comparison.compared = offs.len();
    comparison.tops_out = share([offs.len(), findings.tops.len()]);
    comparison.top_off_m = at_share(&mut offs, 0.5).unwrap_or(0.0);
    comparison.pitched_drawn_flat = share(pitched);
    comparison.flat_drawn_pitched = share(flat);
    comparison.roofs_wrong = share([pitched[0] + flat[0], pitched[1] + flat[1]]);

    let parts = survey.parts_at_once(&|part, own| {
        let cover = cover_of(tiles, part);
        let (mut trees, mut heights) = (TreeCounts::default(), GroundCounts::new());
        trees.add((part, own), ground, &cover);
        heights.add((part, own), bed, &cover);
        let patches = forgotten(part, &cover, ground, scene).into_iter();
        let is_own = |it: &Vec<(i64, i64)>| it.first().is_some_and(|it| own.contains(*it));
        (trees, heights, patches.filter(is_own).collect::<Vec<_>>())
    })?;
    let (mut trees, mut heights) = (TreeCounts::default(), GroundCounts::new());
    for (of_trees, of_heights, patches) in parts {
        trees.join(of_trees);
        heights.join(&of_heights);
        findings.patches.extend(patches);
    }
    for patch in &findings.patches {
        let area_m2 = patch_m2(patch);
        let middle = patch.get(patch.len() / 2).copied().unwrap_or_default();
        findings.forgotten.push((survey.middle_of(middle), area_m2));
    }
    comparison.forgotten = findings.forgotten.len();
    comparison.forgotten_m2 = findings.forgotten.iter().map(|(_, area)| area).sum();

    trees.tell(&mut comparison);
    comparison.trees_built_m = built_trees_m(tiles, survey);
    heights.tell(&mut comparison);
    compare_colours(tiles, scene, &mut comparison);
    Ok((comparison, findings))
}

/// What was counted of the trees, in squares of the survey.
#[derive(Debug, Default)]
struct TreeCounts {
    looked: i64,
    measured: i64,
    built: i64,
    /// How far off the blocks are, together.
    off: f64,
    blocks: u32,
    /// How high the trees of each block are, in metres.
    heights: Vec<f32>,
}

impl TreeCounts {
    /// Counts the blocks that begin in a part's own squares.
    fn add(
        &mut self,
        (part, own): (&Survey, &Window),
        ground: &(dyn Heights + Sync),
        cover: &Cover,
    ) {
        let (columns, rows) = part.size();
        // The first block that begins at a square or after it, and the first after an end.
        let blocks = |from: i64, size: i64, all: i64| {
            let after = |square: i64| (square + COVER_SQUARES - 1) / COVER_SQUARES;
            after(from)..after(from + size).min(all / COVER_SQUARES)
        };
        for row in blocks(own.from.1, own.size.1, rows) {
            for column in blocks(own.from.0, own.size.0, columns) {
                self.add_block(part, ground, cover, (column, row));
            }
        }
    }

    fn add_block(
        &mut self,
        survey: &Survey,
        ground: &(dyn Heights + Sync),
        cover: &Cover,
        (column, row): (i64, i64),
    ) {
        let (mut here, mut real, mut ours, mut roofs) = (0, 0, 0, 0);
        let mut leaves = Vec::new();
        let block = Window {
            from: (column * COVER_SQUARES, row * COVER_SQUARES),
            size: (COVER_SQUARES, COVER_SQUARES),
        };
        for square in block.squares() {
            let marks = cover.get(square);
            roofs += i64::from(marks & ROOF != 0);
            let Some(seen) = survey.at(square) else {
                continue;
            };
            if marks & NEAR_ROOF != 0 {
                continue;
            }
            here += 1;
            ours += i64::from(marks & CROWN != 0);
            if seen.soft >= 0.5 {
                let at = survey.middle_of(square);
                let over = ground.sample(at.1, at.0).map_or(0.0, |it| seen.top_m - it);
                if TREES_M.contains(&over) {
                    real += 1;
                    leaves.push(over);
                }
            }
        }
        // Only the town: where a fiftieth of the block is under roofs.
        if here == 0 || roofs * 50 < COVER_SQUARES * COVER_SQUARES {
            return;
        }
        self.looked += here;
        self.measured += real;
        self.built += ours;
        self.off += i64::abs(real - ours) as f64 / here as f64;
        self.blocks += 1;
        // The highest leaf of a block is as often a wire or a bird.
        self.heights.extend(at_share(&mut leaves, HIGH_AT));
    }

    /// Adds what was counted elsewhere.
    fn join(&mut self, other: Self) {
        self.looked += other.looked;
        self.measured += other.measured;
        self.built += other.built;
        self.off += other.off;
        self.blocks += other.blocks;
        self.heights.extend(other.heights);
    }

    fn tell(mut self, comparison: &mut Comparison) {
        let share = |of: i64| of as f64 / self.looked.max(1) as f64;
        comparison.cover_measured = share(self.measured);
        comparison.cover_built = share(self.built);
        comparison.cover_off = self.off / f64::from(self.blocks.max(1));
        comparison.trees_measured_m = at_share(&mut self.heights, 0.5).unwrap_or(0.0);
    }
}

/// How high the highest tree of a middling block is in the tiles, in metres.
fn built_trees_m(tiles: &[BuiltTile], survey: &Survey) -> f32 {
    let mut ours: HashMap<(i64, i64), f32> = HashMap::new();
    for tree in tiles.iter().flat_map(|tile| &tile.trees) {
        let at = survey.square_of((tree.point.longitude_deg, tree.point.latitude_deg));
        let block = (at.0 / COVER_SQUARES, at.1 / COVER_SQUARES);
        let highest = ours.entry(block).or_default();
        *highest = highest.max(tree.height_m);
    }
    let mut ours: Vec<f32> = ours.into_values().collect();
    at_share(&mut ours, 0.5).unwrap_or(0.0)
}

/// What was counted of the ground, one square in nine: that is enough to tell.
#[derive(Debug)]
struct GroundCounts {
    /// How much of it is off by each step of height: that of a whole city is too much to list.
    offs: Vec<u64>,
    out: u64,
    shore: u64,
    sea_drawn_land: u64,
    land_drawn_sea: u64,
}

impl GroundCounts {
    fn new() -> Self {
        Self {
            offs: vec![0; (OFF_MOST_M * OFF_STEPS) as usize + 1],
            out: 0,
            shore: 0,
            sea_drawn_land: 0,
            land_drawn_sea: 0,
        }
    }

    /// Counts a part's own squares.
    fn add(
        &mut self,
        (part, own): (&Survey, &Window),
        ground: &(dyn Heights + Sync),
        cover: &Cover,
    ) {
        let step = GROUND_STEP;
        for (x, y) in own
            .squares()
            .filter(|(x, y)| x % step == 0 && y % step == 0)
        {
            let at = part.middle_of((x, y));
            let Some(seen) = part.at((x, y)) else {
                continue;
            };
            let Some(here) = ground.sample(at.1, at.0) else {
                continue;
            };
            if seen.is_water && seen.top_m < SHORE_M {
                self.shore += 1;
                self.sea_drawn_land += u64::from(here > DRY_M);
                continue;
            }
            let Some(measured) = seen.ground_m.filter(|_| !seen.is_water && !seen.is_bridge) else {
                continue;
            };
            if measured < SHORE_M {
                self.shore += 1;
                let is_sea = measured > DRY_M && here <= SEA_AT_OR_BELOW_M;
                self.land_drawn_sea += u64::from(is_sea);
            }
            if cover.get((x, y)) & NEAR_ROOF == 0 && here > SEA_AT_OR_BELOW_M {
                let off_m = (here - measured).abs();
                self.out += u64::from(off_m > TOP_OUT_M);
                let step = (off_m.min(OFF_MOST_M) * OFF_STEPS) as usize;
                if let Some(count) = self.offs.get_mut(step) {
                    *count += 1;
                }
            }
        }
    }

    /// Adds what was counted elsewhere.
    fn join(&mut self, other: &Self) {
        for (count, more) in self.offs.iter_mut().zip(&other.offs) {
            *count += more;
        }
        self.out += other.out;
        self.shore += other.shore;
        self.sea_drawn_land += other.sea_drawn_land;
        self.land_drawn_sea += other.land_drawn_sea;
    }

    fn tell(&self, comparison: &mut Comparison) {
        let worth_m2 = SQUARE_M * SQUARE_M * (GROUND_STEP * GROUND_STEP) as f64;
        comparison.sea_drawn_land_m2 = self.sea_drawn_land as f64 * worth_m2;
        comparison.land_drawn_sea_m2 = self.land_drawn_sea as f64 * worth_m2;
        let wrong = self.sea_drawn_land + self.land_drawn_sea;
        comparison.shore_out = wrong as f64 / self.shore.max(1) as f64;
        let all: u64 = self.offs.iter().sum();
        comparison.ground_out = self.out as f64 / all.max(1) as f64;
        let mut before = 0;
        let middle = self.offs.iter().position(|count| {
            before += count;
            before * 2 > all
        });
        comparison.ground_off_m = middle.map_or(0.0, |step| step as f32 / OFF_STEPS);
    }
}

fn compare_colours(tiles: &[BuiltTile], scene: &Mosaic, comparison: &mut Comparison) {
    let mut out = 0;
    for building in tiles.iter().flat_map(|tile| &tile.buildings) {
        let ring = ring_of(building);
        if building.roof == Roof::Deck || outline_m2(&ring) < LARGE_ROOF_M2 {
            continue;
        }
        let (longitude, latitude) = crate::built::middle_of(&ring);
        let seen = scene.sample(latitude.to_radians(), longitude.to_radians(), 10.0);
        let Some((seen, _)) = seen.filter(|(_, trust)| *trust > 0.5) else {
            continue;
        };
        let parts = seen.iter().zip(building.roof_color);
        let off = parts.map(|(seen, here)| (seen - f32::from(here)).abs());
        comparison.colours_compared += 1;
        out += usize::from(off.fold(0.0, f32::max) > COLOUR_OUT);
    }
    comparison.colours_out = out as f64 / comparison.colours_compared.max(1) as f64;
}

/// The ground an outline covers, in square metres.
fn outline_m2(ring: &[Position]) -> f64 {
    let Some(first) = ring.first() else {
        return 0.0;
    };
    let north_m = MEAN_RADIUS_M.to_radians();
    let east_m = north_m * first.1.to_radians().cos();
    let twice: f64 = ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(a, b)| (a.0 - first.0) * (b.1 - first.1) - (b.0 - first.0) * (a.1 - first.1))
        .sum();
    twice.abs() * 0.5 * east_m * north_m
}

impl Comparison {
    /// What was found, one line each.
    pub fn lines(&self) -> Vec<String> {
        let percent = |share: f64| format!("{:.1} in 100", share * 100.0);
        vec![
            format!(
                "{} buildings compared with the survey: the tops of half are within {:.2} m, and {} \
                 are more than {TOP_OUT_M} m out",
                self.compared,
                self.top_off_m,
                percent(self.tops_out)
            ),
            format!(
                "{} pitched roofs are flat here, {} flat roofs are pitched",
                percent(self.pitched_drawn_flat),
                percent(self.flat_drawn_pitched)
            ),
            format!(
                "{} buildings stand where there was nothing, and {} roofs of {:.0} m2 have none",
                self.nothing_there, self.forgotten, self.forgotten_m2
            ),
            format!(
                "trees cover {} of the town's open ground and {} here, {} off from block to block; \
                 the highest of a block is {:.1} m there and {:.1} m here",
                percent(self.cover_measured),
                percent(self.cover_built),
                percent(self.cover_off),
                self.trees_measured_m,
                self.trees_built_m
            ),
            format!(
                "half of the open ground is within {:.2} m and {} is more than {TOP_OUT_M} m out; \
                 {:.0} m2 of water are land here and {:.0} m2 of land are sea, {} of the shore",
                self.ground_off_m,
                percent(self.ground_out),
                self.sea_drawn_land_m2,
                self.land_drawn_sea_m2,
                percent(self.shore_out)
            ),
            format!(
                "{} of {} large roofs have another colour than in the picture",
                percent(self.colours_out),
                self.colours_compared
            ),
        ]
    }
}

/// A picture of part of the survey, north up, with what was found drawn on it: heights over the
/// ground in grey, trees in green, outlines of the town by their roofs, blue for flat ones,
/// orange for gabled and pink for hipped, and roofs it lacks in red.
pub fn picture(
    tiles: &[BuiltTile],
    survey: &Survey,
    ground: &(dyn Heights + Sync),
    findings: &Findings,
    [west, south, east, north]: [f64; 4],
) -> RgbImage {
    let (x0, y0) = survey.square_of((west, south));
    let (x1, y1) = survey.square_of((east, north));
    let (wide, high) = ((x1 - x0).max(1), (y1 - y0).max(1));
    let mut pixels = vec![0_u8; (wide * high * 3) as usize];
    let mut put = |(x, y): (i64, i64), color: [u8; 3]| {
        let (x, y) = (x - x0, y1 - 1 - y);
        if (0..wide).contains(&x) && (0..high).contains(&y) {
            let at = ((y * wide + x) * 3) as usize;
            if let Some(into) = pixels.get_mut(at..at + 3) {
                into.copy_from_slice(&color);
            }
        }
    };
    for square in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
        let at = survey.middle_of(square);
        let (Some(seen), Some(ground)) = (survey.at(square), ground.sample(at.1, at.0)) else {
            continue;
        };
        let bright = (40.0 + (seen.top_m - ground) * 14.0).clamp(0.0, 255.0) as u8;
        put(
            square,
            if seen.soft >= 0.5 {
                [bright / 3, bright, bright / 3]
            } else {
                [bright; 3]
            },
        );
    }
    for building in tiles.iter().flat_map(|tile| &tile.buildings) {
        let ring = ring_of(building);
        let color = match building.roof {
            Roof::Flat | Roof::Deck => [70, 120, 255],
            Roof::Gabled => [255, 170, 40],
            Roof::Hipped | Roof::Pyramid => [255, 80, 230],
        };
        for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            for step in 0..=20 {
                let t = f64::from(step) / 20.0;
                let at = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                put(survey.square_of(at), color);
            }
        }
    }
    for square in findings.patches.iter().flatten() {
        put(*square, [255, 50, 40]);
    }
    RgbImage {
        width: wide as u32,
        height: high as u32,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survey::made_up::{Flat, Stands, place, survey};
    use ow_built::GeoPoint;
    use ow_built::{Tree, TreeSpecies};
    use ow_geo::TileId;

    fn at(east_m: f64, north_m: f64) -> GeoPoint {
        let (longitude_deg, latitude_deg) = place(east_m, north_m);
        GeoPoint {
            latitude_deg,
            longitude_deg,
        }
    }

    /// A building 12 m by 12 m.
    fn building(east_m: f64, north_m: f64, height_m: f32, roof: Roof) -> Building {
        let corners = [(0.0, 0.0), (12.0, 0.0), (12.0, 12.0), (0.0, 12.0)];
        Building {
            footprint: corners
                .iter()
                .map(|(x, y)| at(east_m + x, north_m + y))
                .collect(),
            base_m: 0.0,
            height_m,
            roof,
            roof_height_m: 0.0,
            wall_color: [200; 3],
            roof_color: [120; 3],
            purpose: ow_built::Purpose::Other,
            style: ow_built::Style::Plain,
            ground_m: Vec::new(),
            courts: Vec::new(),
            stilts: None,
        }
    }

    /// Two flat houses, and a tree 10 m high.
    fn stands(x: f64, y: f64) -> Stands {
        let in_house = |east: f64| (east..east + 12.0).contains(&x) && (9.0..21.0).contains(&y);
        let is_tree = (x - 30.0).hypot(y - 35.0) < 5.0;
        match (in_house(9.0) || in_house(60.0), is_tree) {
            (true, _) => Some((5.0, false)),
            (_, true) => Some((10.0, true)),
            _ => None,
        }
    }

    fn compared(buildings: Vec<Building>, trees: Vec<Tree>) -> Comparison {
        let mut tile = BuiltTile::empty(TileId {
            level: 15,
            x: 0,
            y: 0,
        });
        (tile.buildings, tile.trees) = (buildings, trees);
        let scene = Mosaic::new(Vec::new());
        compare(&[tile], &survey(&stands), (&Flat, &Flat), &scene)
            .unwrap()
            .0
    }

    #[test]
    fn a_town_as_it_was_measured_has_nothing_out() {
        let tree = Tree {
            point: at(30.0, 35.0),
            base_m: 0.0,
            height_m: 10.0,
            crown_radius_m: 5.0,
            species: TreeSpecies::LaurelFig,
        };
        let houses = [9.0, 60.0].map(|east| building(east, 9.0, 5.0, Roof::Flat));
        let found = compared(houses.to_vec(), vec![tree]);
        assert_eq!(found.compared, 2);
        assert_eq!((found.tops_out, found.roofs_wrong), (0.0, 0.0));
        assert_eq!((found.nothing_there, found.forgotten), (0, 0));
        assert!(found.cover_off < 0.02, "{found:?}");
        assert!((found.cover_measured - found.cover_built).abs() < 0.02);
        assert_eq!(found.ground_out, 0.0);
    }

    #[test]
    fn what_is_not_as_it_was_measured_is_told() {
        let wrong = vec![
            building(9.0, 9.0, 9.0, Roof::Gabled),
            building(60.0, 60.0, 5.0, Roof::Flat),
        ];
        let found = compared(wrong, Vec::new());
        // The first is too high and should be flat, nothing stands where the second is, and
        // where a house does, none is.
        assert_eq!((found.compared, found.tops_out), (1, 1.0));
        assert_eq!((found.flat_drawn_pitched, found.roofs_wrong), (1.0, 1.0));
        assert_eq!((found.nothing_there, found.forgotten), (1, 1));
        assert!(found.cover_measured > 0.0 && found.cover_built == 0.0);
    }
}
