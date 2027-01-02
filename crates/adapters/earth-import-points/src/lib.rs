//! Point clouds as models: LAS and LAZ files, behind the `las` library.
//!
//! [`PointClouds`] makes a surface of the points that a laser measured from the
//! air. Where the points say which of them are buildings, each building is a
//! thing of its own with walls down to the ground round it, and the rest is left
//! out, for the game has its own ground and trees. Where they do not, all of it
//! is one surface.
//!
//! [`each_return`] hands out the points one by one instead, for the pipeline, which measures
//! what stands on the ground.
//!
//! Only the tools use it. The library is given the file through the port, so it
//! reads nothing else. Should it panic over a spoiled file, that is an error
//! here like any other. No type of it appears in this crate's interface.

mod returns;
mod surface;

pub use returns::{Return, each_return};

use las::{Header, PointData, Reader};
use ow_geo::{Geodetic, LocalFrame, Survey};
use ow_math::DVec3;
use ow_port_import::{ImportAsk, ImportFormat, ImportPort, Imported, Origin, SourceFiles};
use ow_port_models::ModelError;
use std::io::{Cursor, Error as IoError};
use std::panic::{AssertUnwindSafe, catch_unwind};
use surface::Surface;

/// The longest file that is read, in bytes.
const MOST_BYTES: usize = 2 * 1024 * 1024 * 1024;
/// How many points are read at once, and at most.
const AT_ONCE: u64 = 200_000;
const MOST_POINTS: u64 = 1_000_000_000;
/// What pictures raise brightness to.
const GAMMA: f32 = 2.2;
/// How wide the squares are that one corner is made of, in metres, where nobody
/// says.
const USUAL_DETAIL_M: f64 = 1.0;
/// What the points say they are, by the numbers of the format.
const GROUND: u8 = 2;
const BUILDING: u8 = 6;
/// What is no surface: noise below and above, and what was marked as overlap.
const NOISE: [u8; 3] = [7, 12, 18];

/// The import adapter for point clouds.
#[derive(Debug, Default, Clone, Copy)]
pub struct PointClouds;

fn refused(error: las::Error) -> ModelError {
    match error {
        las::Error::Io(error) => ModelError::Malformed(format!("it does not read: {error}")),
        other => ModelError::Malformed(format!("it is no point cloud: {other}")),
    }
}

/// The coordinate system a file says it is in, and what it calls that.
fn system(header: &Header) -> (Option<Survey>, Option<String>) {
    if let Some(words) = header.get_wkt_crs_bytes() {
        let words = String::from_utf8_lossy(words).into_owned();
        // The system of heights, if any, comes after that of places.
        let places = words.split("VERT").next().unwrap_or_default();
        let marks = ["AUTHORITY[\"EPSG\",", "ID[\"EPSG\","];
        let last = marks.iter().filter_map(|mark| places.rsplit_once(mark));
        let code = last.map(|(_, after)| after).next().and_then(|after| {
            let digits = after.trim_start_matches(['"', ' ']);
            let digits = digits.split(|it: char| !it.is_ascii_digit()).next()?;
            digits.parse::<u32>().ok()
        });
        let name = words.split('"').nth(1).unwrap_or_default().to_owned();
        // A grid without a number of its own has that of its degrees last.
        let is_grid = places.contains("PROJ");
        let survey = code.and_then(Survey::of_epsg);
        let survey = survey.filter(|it| !(is_grid && it.is_in_degrees()));
        return (survey, Some(name));
    }
    let Ok(Some(keys)) = header.get_geotiff_crs() else {
        return (None, None);
    };
    let code = keys
        .get_projected_crs_geo_key_value()
        .or(keys.get_geodetic_crs_geo_key_value());
    let survey = code.and_then(|code| Survey::of_epsg(code.into()));
    (survey, code.map(|code| format!("EPSG:{code}")))
}

/// How bright a part of a colour is, from 0 to 1, where `white` is the
/// brightest it can be.
fn bright(part: u16, white: f32) -> f32 {
    (f32::from(part) / white).powf(GAMMA).min(1.0)
}

/// Calls `take` with each point of a file: where it is, what it is and its
/// colour, linear red, green and blue.
fn each_point(
    reader: &mut Reader,
    mut take: impl FnMut([f64; 3], u8, Option<[f32; 3]>) -> Result<(), ModelError>,
) -> Result<(), ModelError> {
    let mut points: PointData = reader.read_points(0).map_err(refused)?;
    // Many programs write colours of a byte where there is room for two.
    let mut white = None;
    loop {
        let read = reader.fill_points(AT_ONCE, &mut points).map_err(refused)?;
        if read == 0 {
            return Ok(());
        }
        let white = *white.get_or_insert_with(|| {
            let parts = points.rgb().into_iter().flatten();
            let most = parts.map(|(r, g, b)| r.max(g).max(b)).max();
            let is_small = most.is_some_and(|it| it <= u16::from(u8::MAX));
            f32::from(if is_small { u8::MAX.into() } else { u16::MAX })
        });
        let mut colors = points.rgb();
        let places = points.x().zip(points.y()).zip(points.z());
        for (((x, y), z), kind) in places.zip(points.classification()) {
            let color = colors.as_mut().and_then(Iterator::next);
            let color = color.map(|(r, g, b)| [r, g, b].map(|it| bright(it, white)));
            if [x, y, z].iter().all(|it| it.is_finite()) && !NOISE.contains(&kind) {
                take([x, y, z], kind, color)?;
            }
        }
    }
}

fn read(bytes: Vec<u8>, ask: &ImportAsk) -> Result<Imported, ModelError> {
    let mut reader = Reader::new(Cursor::new(bytes)).map_err(refused)?;
    let header = reader.header();
    if header.number_of_points() > MOST_POINTS {
        return Err(ModelError::TooLarge("too many points".to_owned()));
    }
    let (survey, named) = system(header);
    let bounds = header.bounds();
    let middle = [
        (bounds.min.x + bounds.max.x) * 0.5,
        (bounds.min.y + bounds.max.y) * 0.5,
        bounds.min.z,
    ];
    if !middle.iter().all(|it| it.is_finite()) {
        return Err(ModelError::Malformed("it is at no place".to_owned()));
    }
    let mut notes = Vec::new();
    let origin = match (&survey, ask.around) {
        (Some(_), Some(around)) => Some(Geodetic::from_degrees(
            around.latitude_deg,
            around.longitude_deg,
            0.0,
        )),
        (Some(survey), None) => Some(survey.place(middle[0], middle[1], middle[2])),
        (None, Some(_)) => {
            return Err(ModelError::Unsupported(format!(
                "coordinate system {:?}, so nobody knows which part of it is there",
                named.unwrap_or_default()
            )));
        }
        (None, None) => {
            notes.push(match named {
                Some(named) => format!("its coordinate system is not known here: {named}"),
                None => "it does not say in which coordinate system it is".to_owned(),
            });
            None
        }
    };
    if let Some(at) = &origin
        && !(at.latitude_deg().abs() <= 90.0 && at.longitude_deg().abs() <= 180.0)
    {
        return Err(ModelError::Malformed(
            "it is at no place on the Earth".to_owned(),
        ));
    }
    let frame = origin.map(LocalFrame::at);
    let place = |[x, y, z]: [f64; 3]| match (&survey, &frame) {
        (Some(survey), Some(frame)) => frame.to_local(survey.place(x, y, z).to_ecef()),
        _ => DVec3::new(x - middle[0], z - middle[2], middle[1] - y),
    };

    // Whether the points say what they are is known once all were looked at, so
    // both surfaces are made.
    let detail_m = if ask.detail_m > 0.0 {
        ask.detail_m
    } else {
        USUAL_DETAIL_M
    };
    let mut buildings = Surface::new(detail_m);
    let mut all = Surface::new(detail_m);
    let within = ask.around.map_or(f64::INFINITY, |around| around.within_m);
    each_point(&mut reader, |at, kind, color| {
        let at = place(at);
        if at.x.hypot(at.z) > within {
            return Ok(());
        }
        match kind {
            BUILDING => buildings.add(at, color)?,
            GROUND => buildings.add_ground(at)?,
            _ => {}
        }
        if buildings.is_empty() {
            all.add(at, color)?;
        }
        Ok(())
    })?;
    let model = if buildings.is_empty() {
        notes.push(
            "its points do not say which of them are buildings, so all of it is one surface"
                .to_owned(),
        );
        all.whole(&ask.limits)?
    } else {
        notes.push("only the points that say they are buildings are taken".to_owned());
        buildings.things(&ask.limits)?
    };
    notes.push(format!("a corner for each {detail_m} m"));
    Ok(Imported {
        model,
        origin: origin.map(|at| Origin {
            latitude_deg: at.latitude_deg(),
            longitude_deg: at.longitude_deg(),
        }),
        credits: Vec::new(),
        notes,
    })
}

impl ImportPort for PointClouds {
    fn formats(&self) -> Vec<ImportFormat> {
        vec![ImportFormat {
            name: "LAS point clouds".to_owned(),
            extensions: vec!["las".to_owned(), "laz".to_owned()],
        }]
    }

    fn import(
        &self,
        files: &dyn SourceFiles,
        name: &str,
        ask: &ImportAsk,
    ) -> Result<Imported, ModelError> {
        let bytes = files.whole(name, MOST_BYTES)?;
        catch_unwind(AssertUnwindSafe(|| read(bytes, ask))).unwrap_or_else(|_| {
            let error = IoError::other("the library gave up over it");
            Err(ModelError::Malformed(error.to_string()))
        })
    }
}

#[cfg(test)]
mod tests;
