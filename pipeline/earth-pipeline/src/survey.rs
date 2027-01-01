//! What stands on the ground of a region, as it was measured: a grid of squares, each with how
//! high the highest thing in it is, how high the ground is, and what the laser met there.

use crate::sources::lidar::{Point, PointKind};
use ow_geo::GeoRect;
use std::io::{Read, Write};
use std::path::Path;

/// How wide a square is, in metres.
pub const SQUARE_M: f64 = 1.5;
/// Metres in one degree of latitude.
const METRES_PER_DEGREE: f64 = 111_320.0;
/// Heights are kept in steps of this many metres, from this low on.
const STEP_M: f32 = 0.02;
const LOWEST_M: f32 = -50.0;
/// What a height that nobody measured is kept as.
const NOT_MEASURED: u16 = 0;
/// What is kept of the points in a square besides their heights: how many there were and how
/// many of them were soft, each up to seven, and whether there was water or a bridge.
const MOST_COUNTED: u8 = 7;
const SOFT_SHIFT: u8 = 3;
const WATER: u8 = 1 << 6;
const BRIDGE: u8 = 1 << 7;
/// What a file of a survey begins with.
const MARK: &[u8; 8] = b"OWSURV01";

/// What was measured in one square.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Square {
    /// How high the highest point is, in metres above the sea.
    pub top_m: f32,
    /// How high the ground or the water is, where the laser reached it.
    pub ground_m: Option<f32>,
    /// The share of its points whose flash had several echoes: leaves, wires and the edges of
    /// roofs.
    pub soft: f32,
    /// Whether any of its points was on water.
    pub is_water: bool,
    /// Whether any was on a bridge.
    pub is_bridge: bool,
}

/// What was measured over a region.
#[derive(Debug, Clone, PartialEq)]
pub struct Survey {
    west_deg: f64,
    south_deg: f64,
    /// How wide and high a square is, in degrees.
    east_step: f64,
    north_step: f64,
    columns: usize,
    rows: usize,
    tops: Vec<u16>,
    grounds: Vec<u16>,
    marks: Vec<u8>,
}

fn kept(height_m: f32) -> u16 {
    let steps = ((height_m - LOWEST_M) / STEP_M).round();
    steps.clamp(1.0, f32::from(u16::MAX)) as u16
}

fn height_m(kept: u16) -> Option<f32> {
    (kept != NOT_MEASURED).then(|| f32::from(kept) * STEP_M + LOWEST_M)
}

impl Survey {
    fn empty(area: &GeoRect) -> Self {
        let middle = (area.south_rad + area.north_rad) / 2.0;
        let east_step = SQUARE_M / (METRES_PER_DEGREE * middle.cos());
        let north_step = SQUARE_M / METRES_PER_DEGREE;
        let across = |from: f64, to: f64, step: f64| ((to - from).to_degrees() / step).ceil();
        let columns = across(area.west_rad, area.east_rad, east_step) as usize;
        let rows = across(area.south_rad, area.north_rad, north_step) as usize;
        Self {
            west_deg: area.west_rad.to_degrees(),
            south_deg: area.south_rad.to_degrees(),
            east_step,
            north_step,
            columns,
            rows,
            tops: vec![NOT_MEASURED; columns * rows],
            grounds: vec![NOT_MEASURED; columns * rows],
            marks: vec![0; columns * rows],
        }
    }

    /// How many squares there are from west to east and from south to north.
    pub fn size(&self) -> (i64, i64) {
        (self.columns as i64, self.rows as i64)
    }

    /// The square a place is in, counted from the west and the south. It may be off the survey.
    pub fn square_of(&self, (longitude_deg, latitude_deg): (f64, f64)) -> (i64, i64) {
        (
            ((longitude_deg - self.west_deg) / self.east_step).floor() as i64,
            ((latitude_deg - self.south_deg) / self.north_step).floor() as i64,
        )
    }

    /// The middle of a square, as longitude and latitude in degrees.
    pub fn middle_of(&self, (column, row): (i64, i64)) -> (f64, f64) {
        self.place_of((column as f64 + 0.5, row as f64 + 0.5))
    }

    /// The place so many squares from the west and the south, as longitude and latitude in
    /// degrees.
    pub fn place_of(&self, (columns, rows): (f64, f64)) -> (f64, f64) {
        (
            self.west_deg + columns * self.east_step,
            self.south_deg + rows * self.north_step,
        )
    }

    fn place(&self, (column, row): (i64, i64)) -> Option<usize> {
        let (columns, rows) = self.size();
        ((0..columns).contains(&column) && (0..rows).contains(&row))
            .then(|| row as usize * self.columns + column as usize)
    }

    /// What was measured in a square. `None` where no point fell.
    pub fn at(&self, square: (i64, i64)) -> Option<Square> {
        let place = self.place(square)?;
        let top_m = height_m(*self.tops.get(place)?)?;
        let marks = *self.marks.get(place)?;
        let points = (marks & MOST_COUNTED).max(1);
        let soft = (marks >> SOFT_SHIFT) & MOST_COUNTED;
        Some(Square {
            top_m,
            ground_m: self.grounds.get(place).copied().and_then(height_m),
            soft: f32::from(soft) / f32::from(points),
            is_water: marks & WATER != 0,
            is_bridge: marks & BRIDGE != 0,
        })
    }

    /// How high the ground is near a place, in metres above the sea: the middle one of those
    /// measured within `reach` squares.
    pub fn ground_near_m(&self, at: (i64, i64), reach: i64) -> Option<f32> {
        let mut found: Vec<u16> = (-reach..=reach)
            .flat_map(|up| (-reach..=reach).map(move |right| (at.0 + right, at.1 + up)))
            .filter_map(|square| self.grounds.get(self.place(square)?).copied())
            .filter(|ground| *ground != NOT_MEASURED)
            .collect();
        let middle = found.len() / 2;
        (!found.is_empty())
            .then(|| *found.select_nth_unstable(middle).1)
            .and_then(height_m)
    }

    /// Writes it to a file, to be read again by [`Survey::read`].
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let describe = |error: std::io::Error| format!("{}: {error}", path.display());
        let partial = path.with_extension("part");
        let file = std::fs::File::create(&partial).map_err(describe)?;
        let mut file = std::io::BufWriter::new(file);
        let mut put = |bytes: &[u8]| file.write_all(bytes).map_err(describe);
        put(MARK)?;
        put(&(self.tops.len() as u64).to_le_bytes())?;
        for heights in [&self.tops, &self.grounds] {
            for row in heights.chunks(self.columns.max(1)) {
                let row: Vec<u8> = row.iter().flat_map(|it| it.to_le_bytes()).collect();
                put(&row)?;
            }
        }
        put(&self.marks)?;
        file.flush().map_err(describe)?;
        std::fs::rename(&partial, path).map_err(describe)
    }

    /// Reads the survey of an area back. `None` if there is none or it is of something else.
    pub fn read(path: &Path, area: &GeoRect) -> Option<Self> {
        let mut survey = Self::empty(area);
        let mut file = std::io::BufReader::new(std::fs::File::open(path).ok()?);
        let (mut mark, mut count) = ([0; 8], [0; 8]);
        file.read_exact(&mut mark).ok()?;
        file.read_exact(&mut count).ok()?;
        if &mark != MARK || u64::from_le_bytes(count) != survey.tops.len() as u64 {
            return None;
        }
        let mut row = vec![0; survey.columns * 2];
        for heights in [&mut survey.tops, &mut survey.grounds] {
            for into in heights.chunks_mut(survey.columns.max(1)) {
                file.read_exact(&mut row).ok()?;
                let heights = row.as_chunks::<2>().0.iter();
                into.iter_mut()
                    .zip(heights)
                    .for_each(|(into, bytes)| *into = u16::from_le_bytes(*bytes));
            }
        }
        file.read_exact(&mut survey.marks).ok()?;
        Some(survey)
    }
}

/// Makes a [`Survey`] of points, in any order.
#[derive(Debug)]
pub struct SurveyBuilder(Survey);

impl SurveyBuilder {
    /// Begins one of an area.
    pub fn new(area: &GeoRect) -> Self {
        Self(Survey::empty(area))
    }

    /// Takes in a point. One off the area is left out.
    pub fn add(&mut self, point: &Point) {
        let survey = &mut self.0;
        let square = survey.square_of((point.longitude_deg, point.latitude_deg));
        let Some(place) = survey.place(square) else {
            return;
        };
        let height = kept(point.height_m);
        if let Some(top) = survey.tops.get_mut(place) {
            *top = height.max(*top);
        }
        if matches!(point.kind, PointKind::Ground | PointKind::Water)
            && let Some(ground) = survey.grounds.get_mut(place)
            && (*ground == NOT_MEASURED || height < *ground)
        {
            *ground = height;
        }
        if let Some(marks) = survey.marks.get_mut(place) {
            let points = *marks & MOST_COUNTED;
            let soft = (*marks >> SOFT_SHIFT) & MOST_COUNTED;
            // The share of the first seven stands for all.
            if points < MOST_COUNTED {
                *marks += 1;
                if point.is_soft && soft < MOST_COUNTED {
                    *marks += 1 << SOFT_SHIFT;
                }
            }
            match point.kind {
                PointKind::Water => *marks |= WATER,
                PointKind::Bridge => *marks |= BRIDGE,
                PointKind::Ground | PointKind::Other => {}
            }
        }
    }

    /// The survey.
    pub fn finish(self) -> Survey {
        self.0
    }
}

/// A made-up survey for tests, of a hundred metres of flat ground at the height of the sea.
#[cfg(test)]
pub(crate) mod made_up {
    use super::*;
    use crate::sources::usgs::Heights;

    /// What stands at a place: how high, and whether it is soft.
    pub(crate) type Stands = Option<(f32, bool)>;

    /// The ground of it.
    pub(crate) struct Flat;

    impl Heights for Flat {
        fn sample(&self, _: f64, _: f64) -> Option<f32> {
            Some(0.0)
        }
    }

    /// The place so many metres from its corner.
    pub(crate) fn place(east_m: f64, north_m: f64) -> (f64, f64) {
        (
            -118.5 + east_m / (METRES_PER_DEGREE * 34.0005_f64.to_radians().cos()),
            34.0 + north_m / METRES_PER_DEGREE,
        )
    }

    /// The survey of what stands at each place, given in metres from its corner.
    pub(crate) fn survey(stands: &dyn Fn(f64, f64) -> Stands) -> Survey {
        let area = GeoRect::from_degrees(-118.5, 34.0, -118.499, 34.0009);
        let mut builder = SurveyBuilder::new(&area);
        for (east, north) in (0..120).flat_map(|x| (0..130).map(move |y| (x, y))) {
            let (east, north) = (f64::from(east) * 0.75 + 0.3, f64::from(north) * 0.75 + 0.3);
            let (longitude_deg, latitude_deg) = place(east, north);
            let stands = stands(east, north);
            builder.add(&Point {
                longitude_deg,
                latitude_deg,
                height_m: stands.map_or(0.0, |(high_m, _)| high_m),
                kind: if stands.is_some() {
                    PointKind::Other
                } else {
                    PointKind::Ground
                },
                is_soft: stands.is_some_and(|(_, is_soft)| is_soft),
            });
        }
        builder.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(east_m: f64, north_m: f64, height_m: f32, kind: PointKind, is_soft: bool) -> Point {
        Point {
            longitude_deg: -118.5 + east_m / (METRES_PER_DEGREE * 34.0005_f64.to_radians().cos()),
            latitude_deg: 34.0 + north_m / METRES_PER_DEGREE,
            height_m,
            kind,
            is_soft,
        }
    }

    fn area() -> GeoRect {
        GeoRect::from_degrees(-118.5, 34.0, -118.499, 34.001)
    }

    #[test]
    fn a_square_keeps_its_top_its_ground_and_what_was_met() {
        let mut builder = SurveyBuilder::new(&area());
        builder.add(&point(4.0, 7.0, 31.5, PointKind::Ground, true));
        builder.add(&point(4.1, 7.1, 42.25, PointKind::Other, true));
        builder.add(&point(4.2, 7.2, 38.0, PointKind::Other, false));
        builder.add(&point(40.0, 7.0, 0.4, PointKind::Water, false));
        builder.add(&point(-9.0, 7.0, 0.4, PointKind::Water, false));
        let survey = builder.finish();
        let square = survey.at((2, 4)).unwrap();
        assert!((square.top_m - 42.25).abs() < 0.02);
        assert!((square.ground_m.unwrap() - 31.5).abs() < 0.02);
        assert!((square.soft - 2.0 / 3.0).abs() < 1e-3 && !square.is_water);
        assert!(survey.at((26, 4)).unwrap().is_water);
        assert!(survey.at((3, 4)).is_none() && survey.at((-1, 4)).is_none());
        assert!((survey.ground_near_m((4, 5), 2).unwrap() - 31.5).abs() < 0.02);
        assert!(survey.ground_near_m((10, 5), 2).is_none());
    }

    #[test]
    fn a_survey_is_read_back_as_it_was_written() {
        let mut builder = SurveyBuilder::new(&area());
        builder.add(&point(4.0, 7.0, 31.5, PointKind::Ground, true));
        builder.add(&point(80.0, 90.0, 12.0, PointKind::Bridge, false));
        let survey = builder.finish();
        let path = std::env::temp_dir().join(format!("survey-{}", std::process::id()));
        survey.write(&path).unwrap();
        assert_eq!(Survey::read(&path, &area()), Some(survey));
        let other = GeoRect::from_degrees(-118.5, 34.0, -118.499, 34.002);
        assert_eq!(Survey::read(&path, &other), None);
        std::fs::remove_file(&path).unwrap();
    }
}
