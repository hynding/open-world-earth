//! Reading CityGML. Its three versions and the many ways in which programs
//! write it differ in what things are called on the way to a face, and agree in
//! what a face is, so that is what is looked for. Names are taken without
//! what stands for their version.

use crate::city::City;
use crate::faces::{Face, Part, Thing};
use crate::malformed;
use ow_port_models::ModelError;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::collections::BTreeMap;

/// How deep the elements of a file may be in each other.
const DEEPEST: usize = 256;
/// The longest text of an element that is kept, in bytes.
const MOST_TEXT: usize = 64 * 1024 * 1024;
/// The finest of the five levels of detail without the rooms inside.
const FINEST_OUTSIDE: u8 = 3;
/// The things that are taken. Of the others there are some in the game, and the
/// ground is its own.
const TAKEN: [&str; 7] = [
    "Building",
    "Bridge",
    "Tunnel",
    "CityFurniture",
    "GenericCityObject",
    "GenericOccupiedSpace",
    "OtherConstruction",
];

/// What an element says of the faces in it.
#[derive(Debug, Clone, Default)]
struct Within {
    part: Option<Part>,
    /// The level of detail.
    detail: Option<u8>,
    /// How many numbers there are for a corner.
    dimensions: Option<usize>,
    /// Whether it is inside a building, or stands for something by another
    /// file.
    is_hidden: bool,
}

/// The name of an element without what is before its colon.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// An attribute, by its name without what is before the colon.
fn attribute(element: &BytesStart<'_>, name: &str) -> Option<String> {
    let mut all = element.attributes();
    let found = all
        .with_checks(false)
        .flatten()
        .find(|it| local(it.key.as_ref()) == name)?;
    Some(found.value.into_owned())
}

/// The numbers in a text, `each` to a corner. Nothing if one is none.
fn corners(text: &str, each: usize) -> Option<Vec<[f64; 3]>> {
    let numbers = text.split_ascii_whitespace().map(str::parse::<f64>);
    let numbers: Vec<f64> = numbers.collect::<Result<_, _>>().ok()?;
    if !(2..=3).contains(&each) || !numbers.len().is_multiple_of(each) {
        return None;
    }
    let corner = |it: &[f64]| {
        let mut corner = [0.0; 3];
        for (slot, number) in corner.iter_mut().zip(it) {
            *slot = *number;
        }
        corner
    };
    let all: Vec<[f64; 3]> = numbers.chunks(each).map(corner).collect();
    let is_number = all.iter().flatten().all(|it| it.is_finite());
    is_number.then_some(all)
}

/// What one thing has so far.
#[derive(Default)]
struct Reading {
    name: String,
    /// Its faces for each level of detail.
    faces: BTreeMap<u8, Vec<Face<[f64; 3]>>>,
}

impl Reading {
    /// The thing in the finest level that shows it from outside.
    fn finish(mut self) -> Option<Thing<[f64; 3]>> {
        let finest = self.faces.range(..=FINEST_OUTSIDE).next_back();
        let finest = finest.or_else(|| self.faces.iter().next());
        let finest = finest.map(|(detail, _)| *detail)?;
        Some(Thing {
            name: self.name,
            faces: self.faces.remove(&finest)?,
        })
    }
}

fn part(name: &str) -> Option<Part> {
    Some(match name {
        "RoofSurface" | "OuterCeilingSurface" => Part::Roof,
        "WallSurface" | "OuterFloorSurface" => Part::Wall,
        "GroundSurface" => Part::Ground,
        "Window" | "Door" | "WindowSurface" | "DoorSurface" => Part::Opening,
        _ => return None,
    })
}

/// Reads a CityGML file.
pub(crate) fn read(bytes: &[u8]) -> Result<City, ModelError> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(true);
    let mut city = City::default();
    let mut stack: Vec<Within> = Vec::new();
    // How deep the thing that is being read is, and where it is a member.
    let mut thing: Option<(usize, Reading)> = None;
    let mut skipped: Option<(usize, String)> = None;
    let mut left_out: BTreeMap<String, usize> = BTreeMap::new();
    let mut is_city = false;
    let mut is_member = false;
    let mut face: Option<Face<[f64; 3]>> = None;
    let mut ring: Option<Vec<[f64; 3]>> = None;
    let mut text = String::new();
    let mut unreadable = 0_usize;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| malformed(format!("it is no CityGML: {error}")))?;
        match event {
            Event::Eof => break,
            Event::Empty(element) => {
                // Nothing is in it, but it may say what the file is in.
                if city.system.is_none() {
                    city.system = attribute(&element, "srsName");
                }
            }
            Event::Start(element) => {
                let name = element.name();
                let name = local(name.as_ref());
                if stack.len() >= DEEPEST {
                    return Err(malformed("its elements are too deep in each other"));
                }
                let mut within = stack.last().cloned().unwrap_or_default();
                text.clear();
                if city.system.is_none() {
                    city.system = attribute(&element, "srsName");
                }
                if let Some(dimensions) = attribute(&element, "srsDimension") {
                    within.dimensions = dimensions.trim().parse().ok();
                }
                if let Some(detail) = name.strip_prefix("lod").and_then(|it| it.chars().next())
                    && let Some(detail) = detail.to_digit(10)
                {
                    within.detail = Some(detail as u8);
                }
                within.part = part(name).or(within.part);
                within.is_hidden |= name.starts_with("Interior")
                    || name.starts_with("interior") && name != "interior"
                    || matches!(
                        name,
                        "ImplicitGeometry" | "BuildingRoom" | "Room" | "ClosureSurface"
                    );
                match name {
                    "CityModel" => is_city = true,
                    "cityObjectMember" | "featureMember" if thing.is_none() => is_member = true,
                    "Polygon" | "PolygonPatch" | "Triangle" | "Rectangle"
                        if thing.is_some() && !within.is_hidden =>
                    {
                        face = Some(Face {
                            part: within.part,
                            rings: Vec::new(),
                        });
                    }
                    "LinearRing" if face.is_some() => ring = Some(Vec::new()),
                    _ if is_member && thing.is_none() && skipped.is_none() => {
                        is_member = false;
                        if TAKEN.contains(&name) {
                            let id = attribute(&element, "id").unwrap_or_default();
                            let reading = Reading {
                                name: id,
                                ..Reading::default()
                            };
                            thing = Some((stack.len(), reading));
                        } else {
                            *left_out.entry(name.to_owned()).or_default() += 1;
                            skipped = Some((stack.len(), name.to_owned()));
                        }
                    }
                    _ => {}
                }
                stack.push(within);
            }
            Event::Text(some) if text.len() < MOST_TEXT => {
                text.push_str(&some);
            }
            Event::End(element) => {
                let name = element.name();
                let name = local(name.as_ref());
                let within = stack.pop().unwrap_or_default();
                match name {
                    "posList" | "pos" => {
                        if let Some(ring) = &mut ring {
                            let each = within.dimensions.unwrap_or(3);
                            match corners(&text, each) {
                                Some(corners) => ring.extend(corners),
                                None => unreadable += 1,
                            }
                        }
                    }
                    "LinearRing" => {
                        if let (Some(ring), Some(face)) = (ring.take(), &mut face) {
                            face.rings.push(ring);
                        }
                    }
                    "Polygon" | "PolygonPatch" | "Triangle" | "Rectangle" => {
                        if let (Some(face), Some((_, thing))) = (face.take(), &mut thing) {
                            let detail = within.detail.unwrap_or(FINEST_OUTSIDE);
                            thing.faces.entry(detail).or_default().push(face);
                        }
                    }
                    // The name of the thing itself and not of a part of it.
                    "name" => {
                        if let Some((depth, thing)) = &mut thing
                            && stack.len() == *depth + 1
                            && !text.is_empty()
                        {
                            thing.name = text.clone();
                        }
                    }
                    "cityObjectMember" | "featureMember" => is_member = false,
                    _ => {}
                }
                text.clear();
                if let Some((_, done)) = thing.take_if(|(depth, _)| *depth == stack.len()) {
                    city.things.extend(done.finish());
                }
                skipped.take_if(|(depth, _)| *depth == stack.len());
            }
            _ => {}
        }
    }
    if !is_city {
        return Err(malformed("there is no city model in it"));
    }
    for (name, count) in left_out {
        city.notes.push(format!("{count} of {name} are left out"));
    }
    if unreadable > 0 {
        let note = format!("{unreadable} lists of corners do not read and are left out");
        city.notes.push(note);
    }
    Ok(city)
}
