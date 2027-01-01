//! City models: where their buildings are, whichever format they come in.

use crate::faces::{Builder, Face, Ground, Thing, along_the_ground};
use crate::{citygml, cityjson, ending, malformed};
use ow_geo::{Geodetic, Survey};
use ow_math::DVec3;
use ow_port_import::{ImportAsk, ImportFormat, ImportPort, Imported, SourceFiles};
use ow_port_models::ModelError;

/// The longest file that is read, in bytes.
const MOST_BYTES: usize = 768 * 1024 * 1024;
/// How near to each other the last corner of a ring and the first are for them
/// to be one, in the units of the file.
const SAME: f64 = 1e-9;

/// What a city model holds, in the coordinates of its survey.
#[derive(Debug, Default)]
pub(crate) struct City {
    pub(crate) things: Vec<Thing<[f64; 3]>>,
    /// What the file calls its coordinate system.
    pub(crate) system: Option<String>,
    pub(crate) credits: Vec<String>,
    pub(crate) notes: Vec<String>,
}

/// The import adapter for CityGML and CityJSON.
#[derive(Debug, Default, Clone, Copy)]
pub struct CityModels;

/// The number in the EPSG register that the name of a coordinate system speaks
/// of, such as `urn:ogc:def:crs:EPSG::25832` or what German registers write.
fn epsg(system: &str) -> Option<u32> {
    let system = system.to_uppercase();
    if let Some((_, zone)) = system.split_once("ETRS89_UTM") {
        let zone: String = zone.chars().take_while(char::is_ascii_digit).collect();
        return Some(25_800 + zone.parse::<u32>().ok().filter(|it| *it < 61)?);
    }
    let (_, after) = system.split_once("EPSG").unwrap_or(("", &system));
    // Between the name and the number there may be a version, in `EPSG/0/` or
    // `EPSG:6.12:`, and behind it a system of heights.
    let first = after.split(',').next()?;
    let numbers = first.split(|it: char| !(it.is_ascii_digit() || it == '.'));
    let mut numbers = numbers.filter_map(|it| it.parse::<u32>().ok());
    numbers.rfind(|number| *number >= 1_000)
}

/// Whether the name of a coordinate system is one of those that say degrees
/// with the latitude first.
fn has_latitude_first(system: &str) -> bool {
    !system.to_uppercase().contains("CRS84")
}

/// A ring without corners that are there twice in a row.
fn tidy(ring: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let is_same = |a: &[f64; 3], b: &[f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < SAME);
    let mut tidy: Vec<[f64; 3]> = Vec::with_capacity(ring.len());
    for corner in ring {
        if tidy.last().is_none_or(|last| !is_same(last, corner)) {
            tidy.push(*corner);
        }
    }
    while let [first, .., last] = tidy.as_slice()
        && is_same(first, last)
    {
        tidy.pop();
    }
    tidy
}

/// The middle of the lowest and the highest of some numbers in threes.
fn middle<'a>(all: impl Iterator<Item = &'a [f64; 3]>) -> Option<([f64; 3], [f64; 3])> {
    let all = all.filter(|at| at.iter().all(|it| it.is_finite()));
    all.fold(None, |ends, at| {
        let (mut low, mut high) = ends.unwrap_or((*at, *at));
        for ((low, high), it) in low.iter_mut().zip(&mut high).zip(at) {
            (*low, *high) = (low.min(*it), high.max(*it));
        }
        Some((low, high))
    })
}

fn placed(thing: &Thing<[f64; 3]>, place: &impl Fn([f64; 3]) -> DVec3) -> Thing<DVec3> {
    let faces = thing.faces.iter().map(|face| Face {
        part: face.part,
        rings: (face.rings.iter())
            .map(|ring| tidy(ring).into_iter().map(place).collect())
            .collect(),
    });
    Thing {
        name: thing.name.clone(),
        faces: faces.collect(),
    }
}

/// Puts a city model on the ground.
fn build(city: City, ask: &ImportAsk) -> Result<Imported, ModelError> {
    let City {
        things,
        system,
        credits,
        mut notes,
    } = city;
    let corners = things.iter().flat_map(|thing| &thing.faces);
    let corners = corners.flat_map(|face| &face.rings).flatten();
    let (low, high) = middle(corners).ok_or_else(|| malformed("there is no building in it"))?;
    let named = system.clone().unwrap_or_default();
    let survey = epsg(&named).and_then(Survey::of_epsg);
    let mut builder = Builder::new(ask.limits);

    let Some(survey) = survey else {
        if ask.around.is_some() {
            return Err(ModelError::Unsupported(format!(
                "coordinate system {named:?}, so nobody knows which part of it is there"
            )));
        }
        notes.push(if named.is_empty() {
            "it does not say in which coordinate system it is".to_owned()
        } else {
            format!("its coordinate system is not known here: {named}")
        });
        let at = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5, low[2]];
        let place = |it: [f64; 3]| DVec3::new(it[0] - at[0], it[2] - at[2], at[1] - it[1]);
        for thing in &things {
            builder.add(&placed(thing, &place))?;
        }
        return Ok(Imported {
            model: builder.finish(),
            origin: None,
            credits,
            notes,
        });
    };

    // The register has the latitude first, which no longitude of this size can
    // be.
    let is_turned = survey.is_in_degrees() && has_latitude_first(&named) && low[0].abs() <= 90.0;
    let unit = if survey.is_in_degrees() {
        1.0
    } else {
        survey.unit_m()
    };
    let on_earth = |it: [f64; 3]| {
        let [east, north] = if is_turned {
            [it[1], it[0]]
        } else {
            [it[0], it[1]]
        };
        survey.place(east, north, it[2])
    };
    let ground = ask.around.as_ref().map(Ground::of).unwrap_or_else(|| {
        let middle = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5, low[2]];
        let at: Geodetic = on_earth(middle);
        Ground::at(at.latitude_deg(), at.longitude_deg(), low[2] * unit)
    });
    let place = |it: [f64; 3]| ground.place(&on_earth(it));
    let mut outside = 0_usize;
    for thing in &things {
        if let Some(around) = ask.around {
            let corners = thing.faces.iter().flat_map(|face| &face.rings).flatten();
            let first = corners.take(1).map(|it| along_the_ground(place(*it)));
            // What is no number is at no place.
            if !first.into_iter().any(|it| it <= around.within_m) {
                outside += 1;
                continue;
            }
        }
        builder.add(&placed(thing, &place))?;
    }
    if outside > 0 {
        notes.push(format!(
            "{outside} things are farther away than was asked for"
        ));
    }
    let origin = ground.origin;
    if !(origin.latitude_deg.abs() <= 90.0 && origin.longitude_deg.abs() <= 360.0) {
        return Err(malformed("it is at no place on the Earth"));
    }
    Ok(Imported {
        model: builder.finish(),
        origin: Some(origin),
        credits,
        notes,
    })
}

impl ImportPort for CityModels {
    fn formats(&self) -> Vec<ImportFormat> {
        let format = |name: &str, extensions: &[&str]| ImportFormat {
            name: name.to_owned(),
            extensions: extensions.iter().map(|it| (*it).to_owned()).collect(),
        };
        vec![
            format("CityGML", &["gml", "citygml", "xml"]),
            format("CityJSON", &["json", "jsonl", "cityjson"]),
        ]
    }

    fn import(
        &self,
        files: &dyn SourceFiles,
        name: &str,
        ask: &ImportAsk,
    ) -> Result<Imported, ModelError> {
        let bytes = files.whole(name, MOST_BYTES)?;
        let city = match ending(name).as_str() {
            "json" | "jsonl" | "cityjson" => cityjson::read(&bytes),
            _ => citygml::read(&bytes),
        }?;
        build(city, ask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinate_systems_are_known_by_their_many_names() {
        for (name, code) in [
            ("EPSG:4326", Some(4326)),
            ("urn:ogc:def:crs:EPSG::25832", Some(25832)),
            ("urn:ogc:def:crs:EPSG:6.12:3068", Some(3068)),
            (
                "urn:ogc:def:crs,crs:EPSG::25832,crs:EPSG::5783",
                Some(25832),
            ),
            ("http://www.opengis.net/def/crs/EPSG/0/6697", Some(6697)),
            ("urn:adv:crs:ETRS89_UTM32*DE_DHHN2016_NH", Some(25832)),
            ("somewhere", None),
        ] {
            assert_eq!(epsg(name), code, "{name}");
        }
    }
}
