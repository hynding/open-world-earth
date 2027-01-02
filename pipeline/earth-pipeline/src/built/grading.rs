//! Ground graded for its roads.
//!
//! A real road lies on ground that was cut and filled until it was level
//! from side to side. The heights of the source are too far apart to show
//! that, so on them a road juts out of a hillside on one side and is buried
//! on the other. Here the heights near each road are brought to the road's
//! own, and the terrain and everything that stands on it use them.

use super::City;
use crate::plan::{FINEST_LEVEL, SAMPLES};
use crate::seafloor::SEA_AT_OR_BELOW_M;
use crate::sources::usgs::Heights;
use ow_built::RoadKind;
use ow_geo::TileId;
use std::collections::HashMap;

/// How far beyond the edge of a road the ground is brought all the way to
/// the road's height, in metres. The heights the ground keeps are up to
/// 12 m apart, and all those around the road have to be level for it.
const LEVEL_BESIDE_M: f64 = 9.0;
/// How far beyond the edge of a road the ground is tilted as the road is, in metres.
const EDGE_M: f64 = 2.0;
/// How much further the ground takes to come back to its own height, in
/// metres.
const FADE_M: f64 = 10.0;
/// Where a place is near two roads the nearer counts for more, by the
/// distance from its edge and this, in metres, to the fourth power.
const EVEN_M: f64 = 1.0;

/// A place among the heights of the finest tiles: columns from the
/// antimeridian and rows from the south pole. A city has tens of millions.
type Step = (u32, u32);

/// The place of a column and a row, if there is one.
fn step_of(column: i64, row: i64) -> Option<Step> {
    Some((u32::try_from(column).ok()?, u32::try_from(row).ok()?))
}

/// The heights that roads have changed.
#[derive(Debug, Default)]
pub struct Grading {
    heights_m: HashMap<Step, f32>,
}

/// The distance between two heights of the finest tiles, in degrees.
fn degrees_per_step() -> f64 {
    TileId::size_rad(FINEST_LEVEL).to_degrees() / f64::from(SAMPLES - 1)
}

impl Grading {
    /// How many heights were changed.
    pub fn len(&self) -> usize {
        self.heights_m.len()
    }

    /// Whether no road changed the ground.
    pub fn is_empty(&self) -> bool {
        self.heights_m.is_empty()
    }

    /// The graded height in metres at one of the places where tiles of a
    /// level keep a height, counted in that level's own steps, or `None`
    /// where the ground was left alone.
    pub fn at_m(&self, level: u8, column: i64, row: i64) -> Option<f32> {
        let finer = FINEST_LEVEL.checked_sub(level)?;
        self.heights_m
            .get(&step_of(column << finer, row << finer)?)
            .copied()
    }
}

/// The ground as the finest tiles of terrain hold it: flat triangles between
/// heights a few metres apart, graded for the roads. What stands on the
/// ground is measured on this and not on the source, so that it meets the
/// ground that is drawn and driven on.
pub struct Ground<'a> {
    source: &'a (dyn Heights + Sync),
    grading: &'a Grading,
}

impl<'a> Ground<'a> {
    /// The ground of a source with a grading.
    pub fn new(source: &'a (dyn Heights + Sync), grading: &'a Grading) -> Self {
        Self { source, grading }
    }
}

impl Heights for Ground<'_> {
    fn sample(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
        let step = degrees_per_step();
        let column = (longitude_deg + 180.0) / step;
        let row = (latitude_deg + 90.0) / step;
        let (west, south) = (column.floor(), row.floor());
        let (east, north) = ((column - west) as f32, (row - south) as f32);
        let corner = |columns: f64, rows: f64| {
            let (column, row) = (west + columns, south + rows);
            let graded = self.grading.at_m(FINEST_LEVEL, column as i64, row as i64);
            graded.or_else(|| self.source.sample(row * step - 90.0, column * step - 180.0))
        };
        // Each square is two triangles that meet from south-west to
        // north-east.
        let low = corner(0.0, 0.0)?;
        let high = corner(1.0, 1.0)?;
        Some(if east >= north {
            let side = corner(1.0, 0.0)?;
            low + (side - low) * east + (high - side) * north
        } else {
            let side = corner(0.0, 1.0)?;
            low + (side - low) * north + (high - side) * east
        })
    }
}

/// What the roads near one place ask of it.
struct Asked {
    weight: f64,
    weighted_m: f64,
    /// How far it is from the edge of the nearest road, in metres.
    beside_m: f64,
}

impl City<'_> {
    /// The ground as its roads need it. Bridges and piers stand over the
    /// ground and paths follow it, so none of them change it.
    pub fn grading(&self) -> Grading {
        let step = degrees_per_step();
        let mut asked: HashMap<Step, Asked> = HashMap::new();
        for way in &self.ways {
            if way.on_pier || way.kind == RoadKind::Path {
                continue;
            }
            let half_m = f64::from(way.width_m) / 2.0;
            let reach_m = half_m + LEVEL_BESIDE_M + FADE_M;
            let reach = (
                reach_m / self.metric.east_m_per_degree,
                reach_m / super::METRES_PER_DEGREE,
            );
            let laid = self.laid(way, 0.0);
            let tilts = self.tilts(way, &laid);
            for (pair, tilt) in laid.windows(2).zip(tilts.windows(2)) {
                let ([a, b], [tilt_a, tilt_b]) = (pair, tilt) else {
                    continue;
                };
                if a.on_bridge {
                    continue;
                }
                let heights_m = (
                    f64::from(self.ground_m(a.at)),
                    f64::from(self.ground_m(b.at)),
                );
                let (from, to) = (self.metric.metres(a.at), self.metric.metres(b.at));
                let along = (to.0 - from.0, to.1 - from.1);
                let length_2 = (along.0 * along.0 + along.1 * along.1).max(1.0e-6);
                let steps = |low: f64, high: f64, origin: f64| {
                    ((low + origin) / step).ceil() as i64..=((high + origin) / step).floor() as i64
                };
                for row in steps(
                    a.at.1.min(b.at.1) - reach.1,
                    a.at.1.max(b.at.1) + reach.1,
                    90.0,
                ) {
                    for column in steps(
                        a.at.0.min(b.at.0) - reach.0,
                        a.at.0.max(b.at.0) + reach.0,
                        180.0,
                    ) {
                        let place = self
                            .metric
                            .metres((column as f64 * step - 180.0, row as f64 * step - 90.0));
                        let off = (place.0 - from.0, place.1 - from.1);
                        let t = ((off.0 * along.0 + off.1 * along.1) / length_2).clamp(0.0, 1.0);
                        let beside_m =
                            ((off.0 - along.0 * t).hypot(off.1 - along.1 * t) - half_m).max(0.0);
                        if beside_m >= LEVEL_BESIDE_M + FADE_M {
                            continue;
                        }
                        // The ground beside a road that is tilted goes on as it is at its edge.
                        let long_m = length_2.sqrt();
                        let left_m = (along.0 * off.1 - along.1 * off.0) / long_m;
                        let tilt = tilt_a + (tilt_b - tilt_a) * t;
                        let tilted_m = tilt * left_m.clamp(-half_m - EDGE_M, half_m + EDGE_M);
                        let weight = f64::from(way.width_m) / (beside_m + EVEN_M).powi(4);
                        let Some(place) = step_of(column, row) else {
                            continue;
                        };
                        let of = asked.entry(place).or_insert(Asked {
                            weight: 0.0,
                            weighted_m: 0.0,
                            beside_m,
                        });
                        of.weight += weight;
                        of.weighted_m +=
                            weight * (heights_m.0 + (heights_m.1 - heights_m.0) * t + tilted_m);
                        of.beside_m = of.beside_m.min(beside_m);
                    }
                }
            }
        }
        let heights_m = asked
            .into_iter()
            .filter_map(|((column, row), of)| {
                let at = (
                    f64::from(column) * step - 180.0,
                    f64::from(row) * step - 90.0,
                );
                let own_m = self.elevation.sample(at.1, at.0)?;
                // The sea is not filled in for the road beside it.
                if own_m <= SEA_AT_OR_BELOW_M {
                    return None;
                }
                let away = ((of.beside_m - LEVEL_BESIDE_M) / FADE_M).clamp(0.0, 1.0);
                let away = away * away * (3.0 - 2.0 * away);
                let road_m = of.weighted_m / of.weight;
                let height_m = road_m + (f64::from(own_m) - road_m) * away;
                Some(((column, row), height_m as f32))
            })
            .collect();
        Grading { heights_m }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::overture::Row;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;
    use ow_math::DVec3;

    /// Ground that is all bumps between the heights a tile holds.
    struct Bumps;

    impl Heights for Bumps {
        fn sample(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
            Some(((latitude_deg * 9_000.0).sin() + (longitude_deg * 7_000.0).cos()) as f32 * 3.0)
        }
    }

    #[test]
    fn the_ground_measured_on_is_the_ground_of_the_tiles_mesh() {
        let id = TileId::containing(FINEST_LEVEL, 34.0_f64.to_radians(), -118.5_f64.to_radians());
        let cells = i64::from(SAMPLES) - 1;
        let step = degrees_per_step();
        let first = (i64::from(id.x) * cells, i64::from(id.y) * cells);
        // One height in the middle of the tile is graded.
        let graded = (first.0 + 30, first.1 + 30);
        let grading = Grading {
            heights_m: HashMap::from([(step_of(graded.0, graded.1).unwrap(), 11.0)]),
        };
        let mut heights = Vec::new();
        for row in first.1 - 1..=first.1 + cells + 1 {
            for column in first.0 - 1..=first.0 + cells + 1 {
                heights.extend(grading.at_m(FINEST_LEVEL, column, row).or_else(|| {
                    Bumps.sample(row as f64 * step - 90.0, column as f64 * step - 180.0)
                }));
            }
        }
        let tile = ow_terrain::TerrainTile::new(id, SAMPLES, heights, Vec::new()).unwrap();
        let mesh = ow_terrain::build_mesh(&tile, 0.0, 1.0);
        let ground = Ground::new(&Bumps, &grading);
        let mut highest_m = 0.0_f32;
        for triangle in mesh.indices.chunks(3) {
            let middle = triangle.iter().fold(DVec3::ZERO, |sum, index| {
                let [x, y, z] = mesh.positions[*index as usize].map(f64::from);
                sum + DVec3::new(x, y, z) / 3.0
            });
            let there = ow_geo::Geodetic::from_ecef(mesh.center + middle);
            let height_m = ground
                .sample(there.latitude_deg(), there.longitude_deg())
                .unwrap();
            highest_m = highest_m.max(height_m);
            assert!(
                (f64::from(height_m) - there.height_m).abs() < 0.05,
                "{height_m} is not {}",
                there.height_m
            );
        }
        // A third of the graded height and whatever the other two are.
        assert!(highest_m > 11.0 / 3.0, "{highest_m}");
    }

    #[test]
    fn coarser_tiles_keep_the_graded_heights_at_their_own_places() {
        let grading = Grading {
            heights_m: HashMap::from([((40, 80), 5.0)]),
        };
        assert_eq!(grading.at_m(FINEST_LEVEL, 40, 80), Some(5.0));
        assert_eq!(grading.at_m(FINEST_LEVEL - 1, 20, 40), Some(5.0));
        assert_eq!(grading.at_m(FINEST_LEVEL - 3, 5, 10), Some(5.0));
        assert_eq!(grading.at_m(FINEST_LEVEL, 41, 80), None);
        assert_eq!(grading.at_m(FINEST_LEVEL + 1, 80, 160), None);
    }

    /// A hillside that rises 3 m in every 10 to the north, from the sea.
    struct Hillside;

    impl Heights for Hillside {
        fn sample(&self, latitude_deg: f64, _: f64) -> Option<f32> {
            Some(((latitude_deg - 34.04) * super::super::METRES_PER_DEGREE * 0.3).max(0.0) as f32)
        }
    }

    #[test]
    fn ground_is_level_across_a_road_along_a_hillside_and_left_alone_away_from_it() {
        const STREET: f64 = 34.05;
        let mut wkb = vec![1, 2, 0, 0, 0, 2, 0, 0, 0];
        for longitude in [-118.51_f64, -118.49] {
            wkb.extend(longitude.to_le_bytes());
            wkb.extend(STREET.to_le_bytes());
        }
        let text = |text: &str| Value::Text(text.to_owned());
        let street: Row = vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            ("subtype".to_owned(), text("road")),
            ("class".to_owned(), text("secondary")),
        ];
        let bounds = GeoRect::from_degrees(-118.52, 34.03, -118.48, 34.07);
        let scene = Mosaic::new(Vec::new());
        let as_it_is = Grading::default();
        let before = Ground::new(&Hillside, &as_it_is);
        let mut city = City::new(bounds, &before, &scene);
        city.add_segments(&[street]);
        let grading = city.grading();
        assert!(!grading.is_empty());
        let after = Ground::new(&Hillside, &grading);
        // Heights at some metres north of the street's middle.
        let across = |ground: &Ground<'_>, north_m: f64| {
            let latitude = STREET + north_m / super::super::METRES_PER_DEGREE;
            ground.sample(latitude, -118.5).unwrap()
        };
        assert!(across(&before, 5.0) - across(&before, -5.0) > 2.9);
        assert!((across(&after, 5.0) - across(&after, -5.0)).abs() < 0.05);
        assert!((across(&after, 0.0) - across(&before, 0.0)).abs() < 0.05);
        for far_m in [-40.0, 40.0] {
            assert!((across(&after, far_m) - across(&before, far_m)).abs() < 1.0e-3);
        }
    }
}
