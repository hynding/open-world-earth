//! A survey too large for memory: in a file, made and looked through part by part.

use super::{NOT_MEASURED, Survey, SurveyBuilder, Window};
use ow_geo::GeoRect;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// A survey of more squares than one part has is kept on disk, and a part of it at a time is in
/// memory: so many squares to each side, and so many more around it that what stands on its edge
/// is seen whole.
pub const PART_SQUARES: i64 = 12 * PAGE_SQUARES;
/// It is measured in parts so large, which share few files of the source, and looked through in
/// smaller ones, as what is worked out for each square takes more room than the square.
const LOOKED_AT_SQUARES: i64 = 6 * PAGE_SQUARES;
const MORE_SQUARES: i64 = 128;
/// What is looked up in it here and there is read in pages of so many squares to each side, of
/// which so many are kept.
const PAGE_SQUARES: i64 = 1_024;
const PAGES_KEPT: usize = 100;
const PAGE_COUNT: usize = (PAGE_SQUARES * PAGE_SQUARES) as usize;
/// A square on disk: its top and its ground, two bytes each, and its marks.
const SQUARE_BYTES: usize = 5;

/// What measures the area of a part: it is given where to put its points, and gives back the
/// survey and the day of the last of them, as YYYY-MM-DD.
pub type Measure<'a> = dyn FnMut(&GeoRect, SurveyBuilder) -> Result<(Survey, String), String> + 'a;

/// What is kept of a square: its top, its ground and its marks.
type Kept = (u16, u16, u8);

/// A page of a survey as it is in its file, with the squares of a row side by side.
#[derive(Debug)]
struct Page {
    bytes: Vec<u8>,
    /// When it was last looked at.
    used: u64,
}

/// A survey in a file, page after page. Pages that nothing was written to are empty.
#[derive(Debug)]
pub(super) struct OnDisk {
    path: PathBuf,
    /// How many pages there are from west to east.
    across: i64,
    /// How many squares a part that is looked through has to each side.
    part_squares: i64,
    read: Mutex<ReadPages>,
}

#[derive(Debug)]
struct ReadPages {
    file: std::fs::File,
    pages: HashMap<i64, Page>,
    clock: u64,
    /// What went wrong first.
    trouble: Option<String>,
}

impl PartialEq for OnDisk {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path
    }
}

impl Page {
    fn at(&self, place: usize) -> Option<Kept> {
        let squares = self.bytes.as_chunks::<SQUARE_BYTES>().0;
        let [a, b, c, d, marks] = *squares.get(place)?;
        let (top, ground) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
        Some((top, ground, marks))
    }
}

impl ReadPages {
    /// Reads a page out of the file.
    fn read(&mut self, number: i64) -> std::io::Result<Page> {
        let mut bytes = vec![0; PAGE_COUNT * SQUARE_BYTES];
        let start = number as u64 * bytes.len() as u64;
        self.file.seek(SeekFrom::Start(start))?;
        let mut read = 0;
        while let Some(rest) = bytes.get_mut(read..).filter(|rest| !rest.is_empty()) {
            match self.file.read(rest)? {
                // The file ends with the last page that has anything in it.
                0 => break,
                more => read += more,
            }
        }
        Ok(Page { bytes, used: 0 })
    }

    /// The page of a number, from memory if it is there.
    fn page(&mut self, number: i64) -> Option<&Page> {
        self.clock += 1;
        if !self.pages.contains_key(&number) {
            let page = match self.read(number) {
                Ok(page) => page,
                Err(error) => {
                    self.trouble.get_or_insert(error.to_string());
                    return None;
                }
            };
            if self.pages.len() >= PAGES_KEPT {
                let oldest = self.pages.iter().min_by_key(|(_, page)| page.used);
                if let Some(oldest) = oldest.map(|(number, _)| *number) {
                    self.pages.remove(&oldest);
                }
            }
            self.pages.insert(number, page);
        }
        let clock = self.clock;
        let page = self.pages.get_mut(&number)?;
        page.used = clock;
        Some(page)
    }
}

impl OnDisk {
    /// What is kept of a square.
    pub(super) fn at(&self, (x, y): (i64, i64)) -> Option<Kept> {
        let number = y.div_euclid(PAGE_SQUARES) * self.across + x.div_euclid(PAGE_SQUARES);
        let place = y.rem_euclid(PAGE_SQUARES) * PAGE_SQUARES + x.rem_euclid(PAGE_SQUARES);
        let mut read = self.read.lock().ok()?;
        read.page(number)?.at(place as usize)
    }

    fn describe(&self, error: impl std::fmt::Display) -> String {
        format!("{}: {error}", self.path.display())
    }
}

impl Survey {
    /// Whether the survey of an area is too large for memory.
    pub fn is_large(area: &GeoRect) -> bool {
        Self::over(area).whole().count() > (PART_SQUARES * PART_SQUARES) as usize
    }

    /// Has `see` look at several parts at once, as [`Survey::each_part`] does at one after the
    /// other, and gives back what it says of each, in their order.
    pub fn parts_at_once<T: Send>(
        &self,
        see: &(dyn Fn(&Self, &Window) -> T + Sync),
    ) -> Result<Vec<T>, String> {
        let Some(on_disk) = &self.on_disk else {
            return Ok(vec![see(self, &self.held)]);
        };
        let parts: Vec<Window> = self.whole().pieces(on_disk.part_squares).collect();
        let next = AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let see_some = || {
            let mut said = Vec::new();
            loop {
                let number = next.fetch_add(1, Ordering::Relaxed);
                let Some(own) = parts.get(number) else {
                    return Ok(said);
                };
                said.push((number, see(&self.part(on_disk, own)?, own)));
            }
        };
        let said: Result<Vec<Vec<(usize, T)>>, String> = std::thread::scope(|scope| {
            let running: Vec<_> = (0..threads).map(|_| scope.spawn(see_some)).collect();
            let ended = running.into_iter().map(|thread| {
                let ended = thread.join();
                ended.unwrap_or_else(|_| Err("a part of the survey could not be seen".to_owned()))
            });
            ended.collect()
        });
        let mut said: Vec<(usize, T)> = said?.into_iter().flatten().collect();
        said.sort_by_key(|(number, _)| *number);
        Ok(said.into_iter().map(|(_, it)| it).collect())
    }

    /// A part with what is round it, in memory.
    fn part(&self, on_disk: &OnDisk, own: &Window) -> Result<Self, String> {
        let mut part = self.holding(own.wider(MORE_SQUARES).within(&self.whole()));
        part.fill(on_disk)
            .map_err(|error| on_disk.describe(error))?;
        Ok(part)
    }

    /// Has `see` look at it part by part. It is given the part, with what is around it, and which
    /// of the squares are the part's own: what stands there is for it to tell, and what stands on
    /// the rest for another part. A survey in memory is one part.
    pub fn each_part(&self, see: &mut dyn FnMut(&Self, &Window)) -> Result<(), String> {
        let Some(on_disk) = &self.on_disk else {
            see(self, &self.held);
            return Ok(());
        };
        for own in self.whole().pieces(on_disk.part_squares) {
            let part = self.part(on_disk, &own)?;
            see(&part, &own);
        }
        self.checked()
    }

    /// Fills what it holds from a file.
    fn fill(&mut self, on_disk: &OnDisk) -> Result<(), String> {
        let mut read = on_disk.read.lock().map_err(|error| error.to_string())?;
        let pages = Window {
            from: (
                self.held.from.0.div_euclid(PAGE_SQUARES) * PAGE_SQUARES,
                self.held.from.1.div_euclid(PAGE_SQUARES) * PAGE_SQUARES,
            ),
            size: (
                self.held.size.0 + PAGE_SQUARES,
                self.held.size.1 + PAGE_SQUARES,
            ),
        };
        for page in pages.pieces(PAGE_SQUARES) {
            let (x, y) = page.from;
            if !self.whole().contains((x, y)) {
                continue;
            }
            let number = y / PAGE_SQUARES * on_disk.across + x / PAGE_SQUARES;
            let kept = read.read(number).map_err(|error| error.to_string())?;
            let page = Window {
                from: (x, y),
                size: (PAGE_SQUARES, PAGE_SQUARES),
            };
            for square in page.within(&self.held).squares() {
                let (Some(from), Some(to)) = (page.place(square), self.held.place(square)) else {
                    continue;
                };
                let Some((top, ground, marks)) = kept.at(from) else {
                    continue;
                };
                if let Some(into) = self.tops.get_mut(to) {
                    *into = top;
                }
                if let Some(into) = self.grounds.get_mut(to) {
                    *into = ground;
                }
                if let Some(into) = self.marks.get_mut(to) {
                    *into = marks;
                }
            }
        }
        Ok(())
    }

    /// Whether all that was looked up could be read.
    pub fn checked(&self) -> Result<(), String> {
        let Some(on_disk) = &self.on_disk else {
            return Ok(());
        };
        let read = on_disk.read.lock().map_err(|error| error.to_string())?;
        match &read.trouble {
            Some(trouble) => Err(on_disk.describe(trouble)),
            None => Ok(()),
        }
    }

    /// Opens a survey in a file, made by `measure` part by part where it is not yet. Each part is
    /// kept once it is made, so that one that was broken off goes on where it was. `measure` is
    /// given the area of a part and where to put its points, and says on which day the last of
    /// them was measured. One after `last_day` is refused.
    pub fn in_parts(
        path: &Path,
        area: &GeoRect,
        last_day: &str,
        measure: &mut Measure<'_>,
    ) -> Result<Self, String> {
        Self::in_parts_of(PART_SQUARES, path, (area, last_day), measure)
    }

    fn in_parts_of(
        part_squares: i64,
        path: &Path,
        (area, last_day): (&GeoRect, &str),
        measure: &mut Measure<'_>,
    ) -> Result<Self, String> {
        let describe = |error: std::io::Error| format!("{}: {error}", path.display());
        let mut survey = Self::over(area);
        let across = (survey.size().0 + PAGE_SQUARES - 1) / PAGE_SQUARES;
        let done = path.with_extension("parts");
        let mut made = std::fs::read_to_string(&done).unwrap_or_default();
        let mut file = std::fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(made.is_empty())
            .open(path)
            .map_err(describe)?;
        for own in survey.whole().pieces(part_squares) {
            let name = format!("{} {} ", own.from.0, own.from.1);
            let day = made.lines().find_map(|line| line.strip_prefix(&name));
            if let Some(day) = day {
                // Dates written like this compare rightly as text.
                if day.trim() > last_day {
                    return Err(format!(
                        "{}: measured until {}, and not {last_day}",
                        path.display(),
                        day.trim()
                    ));
                }
                continue;
            }
            // A little more, so that no point between two parts is lost: what falls in no square
            // of the part is passed over.
            let corner =
                |(x, y): (i64, i64), by: f64| survey.place_of((x as f64 + by, y as f64 + by));
            let end = (own.from.0 + own.size.0, own.from.1 + own.size.1);
            let (low, high) = (corner(own.from, -0.5), corner(end, 0.5));
            let over = GeoRect::from_degrees(low.0, low.1, high.0, high.1);
            let over = GeoRect {
                west_rad: over.west_rad.max(area.west_rad),
                south_rad: over.south_rad.max(area.south_rad),
                east_rad: over.east_rad.min(area.east_rad),
                north_rad: over.north_rad.min(area.north_rad),
            };
            let (part, day) = measure(&over, SurveyBuilder::of(survey.holding(own)))?;
            part.write_pages(&mut file, across).map_err(describe)?;
            file.sync_data().map_err(describe)?;
            made.push_str(&name);
            made.push_str(&day);
            made.push('\n');
            std::fs::write(&done, &made).map_err(describe)?;
        }
        survey.on_disk = Some(Arc::new(OnDisk {
            path: path.to_owned(),
            across,
            part_squares: part_squares.min(LOOKED_AT_SQUARES),
            read: Mutex::new(ReadPages {
                file,
                pages: HashMap::new(),
                clock: 0,
                trouble: None,
            }),
        }));
        Ok(survey)
    }

    /// Writes what it holds into the pages of a file. A page with nothing in it is left out, and
    /// takes no room.
    fn write_pages(&self, file: &mut std::fs::File, across: i64) -> std::io::Result<()> {
        for page in self.held.pieces(PAGE_SQUARES) {
            let (x, y) = page.from;
            let mut bytes = vec![0; PAGE_COUNT * SQUARE_BYTES];
            let whole = Window {
                from: (x, y),
                size: (PAGE_SQUARES, PAGE_SQUARES),
            };
            let mut is_empty = true;
            for square in page.squares() {
                let (Some(from), Some(to)) = (self.held.place(square), whole.place(square)) else {
                    continue;
                };
                let Some((top, ground, marks)) = self.kept_at(from) else {
                    continue;
                };
                let ([a, b], [c, d]) = (top.to_le_bytes(), ground.to_le_bytes());
                is_empty &= top == NOT_MEASURED;
                let to = to * SQUARE_BYTES;
                if let Some(into) = bytes.get_mut(to..to + SQUARE_BYTES) {
                    into.copy_from_slice(&[a, b, c, d, marks]);
                }
            }
            if !is_empty {
                let number = y / PAGE_SQUARES * across + x / PAGE_SQUARES;
                file.seek(SeekFrom::Start(number as u64 * bytes.len() as u64))?;
                file.write_all(&bytes)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::lidar::{Point, PointKind};

    /// Points here and there over some two kilometres, drawn anew the same each time.
    fn scattered() -> (GeoRect, Vec<Point>) {
        let area = GeoRect::from_degrees(-118.5, 34.0, -118.478, 34.019);
        let mut drawn = 7_u64;
        let mut draw = || {
            drawn = drawn
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888);
            (drawn >> 40) as f64 / f64::from(1 << 24)
        };
        let points = (0..60_000).map(|number| {
            // Many of them in the same few squares.
            let spread = if number % 3 == 0 { 0.002 } else { 1.0 };
            Point {
                longitude_deg: -118.5 + 0.022 * (0.68 + draw() * 0.32 * spread),
                latitude_deg: 34.0 + 0.019 * (0.68 + draw() * 0.32 * spread),
                height_m: (draw() * 90.0) as f32,
                kind: [PointKind::Ground, PointKind::Other, PointKind::Bridge][number % 7 % 3],
                is_soft: draw() < 0.5,
            }
        });
        (area, points.collect())
    }

    #[test]
    fn a_survey_on_disk_is_the_same_as_one_in_memory() {
        let (area, points) = scattered();
        let mut builder = SurveyBuilder::new(&area);
        points.iter().for_each(|point| builder.add(point));
        let whole = builder.finish();
        let path = std::env::temp_dir().join(format!("parts-{}.pages", std::process::id()));
        let _ = std::fs::remove_file(path.with_extension("parts"));
        let mut asked = 0;
        let mut open = |last_day: &str| {
            Survey::in_parts_of(
                PAGE_SQUARES,
                &path,
                (&area, last_day),
                &mut |over, mut builder| {
                    asked += 1;
                    let here = points.iter().rev().filter(|point| {
                        let (latitude, longitude) = (point.latitude_deg, point.longitude_deg);
                        over.contains(latitude.to_radians(), longitude.to_radians())
                    });
                    here.for_each(|point| builder.add(point));
                    Ok((builder.finish(), "2023-12-08".to_owned()))
                },
            )
        };
        let parted = open("2023-12-08").unwrap();
        // Another time nothing is measured again, and what is too new is refused all the same.
        assert!(open("2023-12-08").is_ok());
        assert!(open("2023-12-07").unwrap_err().contains("2023-12-08"));
        assert_eq!(asked, 4);

        for square in points
            .iter()
            .map(|it| whole.square_of((it.longitude_deg, it.latitude_deg)))
        {
            assert!(whole.at(square).is_some());
            assert_eq!(parted.at(square), whole.at(square));
            assert_eq!(
                parted.ground_near_m(square, 2),
                whole.ground_near_m(square, 2)
            );
        }
        assert_eq!(parted.at((-1, 5)), None);
        assert_eq!(parted.at((10, 10)), None);
        let mut seen = 0;
        parted
            .each_part(&mut |part, own| {
                seen += own.count();
                assert!(
                    own.squares()
                        .all(|square| part.at(square) == whole.at(square))
                );
                // What is round it is there as well.
                let beside = (own.from.0 - 1, own.from.1 + 300);
                assert_eq!(part.at(beside), whole.at(beside));
            })
            .unwrap();
        assert_eq!(seen, whole.held().count());
        let firsts = parted.parts_at_once(&|part, own| (own.from, part.at(own.from)));
        let firsts: Vec<_> = firsts.unwrap();
        let corners = [(0, 0), (1_024, 0), (0, 1_024), (1_024, 1_024)];
        assert_eq!(firsts, corners.map(|square| (square, whole.at(square))));
        std::fs::remove_file(path.with_extension("parts")).unwrap();
        std::fs::remove_file(path).unwrap();
    }
}
