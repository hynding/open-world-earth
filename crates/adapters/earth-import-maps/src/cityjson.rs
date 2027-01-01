//! Reading CityJSON 1 and 2, as one document or with a line for each thing.

use crate::city::City;
use crate::faces::{Face, Part, Thing};
use crate::malformed;
use ow_null::NullCodec;
use ow_port_codec::{CodecPort, DataFormat, Value};
use ow_port_models::ModelError;
use std::collections::BTreeMap;

/// The kinds of things that are taken, with the kinds of their parts.
const TAKEN: [&str; 7] = [
    "Building",
    "Bridge",
    "Tunnel",
    "CityFurniture",
    "GenericCityObject",
    "OtherConstruction",
    "+",
];
/// The finest level of detail without the rooms inside.
const BELOW_ROOMS: f64 = 4.0;
/// How many lists may be in each other in a geometry.
const DEEPEST: usize = 6;

fn list<'a>(from: &'a Value, name: &str) -> &'a [Value] {
    from.get(name).and_then(Value::as_array).unwrap_or_default()
}

/// The places of corners, which whole numbers stand for.
struct Corners<'a> {
    vertices: &'a [Value],
    scale: [f64; 3],
    moved: [f64; 3],
}

fn three(from: Option<&Value>, otherwise: f64) -> [f64; 3] {
    let mut three = [otherwise; 3];
    let from = from.and_then(Value::as_array).unwrap_or_default();
    for (slot, number) in three.iter_mut().zip(from) {
        *slot = number.as_f64().unwrap_or(otherwise);
    }
    three
}

impl Corners<'_> {
    fn at(&self, number: &Value) -> Option<[f64; 3]> {
        let number = usize::try_from(number.as_i64()?).ok()?;
        let vertex = self.vertices.get(number)?.as_array()?;
        let mut at = [0.0; 3];
        let how = self.scale.iter().zip(&self.moved);
        for ((slot, number), (scale, moved)) in at.iter_mut().zip(vertex).zip(how) {
            *slot = number.as_f64()? * scale + moved;
        }
        at.iter().all(|it| it.is_finite()).then_some(at)
    }

    fn face(&self, rings: &[Value], part: Option<Part>) -> Option<Face<[f64; 3]>> {
        let ring = |ring: &Value| -> Option<Vec<[f64; 3]>> {
            ring.as_array()?.iter().map(|it| self.at(it)).collect()
        };
        let rings: Option<Vec<_>> = rings.iter().map(ring).collect();
        rings.map(|rings| Face { part, rings })
    }
}

/// Whether a list is one of numbers, and so a ring.
fn is_ring(value: &Value) -> bool {
    let first = value.as_array().and_then(<[Value]>::first);
    first.is_some_and(|first| first.as_i64().is_some())
}

/// Takes the faces out of the lists in lists of a geometry. `kinds` are lists of
/// the same shape with what each face is.
fn faces(
    from: &Value,
    kinds: Option<&Value>,
    parts: &[Option<Part>],
    corners: &Corners<'_>,
    depth: usize,
    out: &mut Vec<Face<[f64; 3]>>,
) {
    let Some(all) = from.as_array() else { return };
    if depth > DEEPEST {
        return;
    }
    if all.first().is_some_and(is_ring) {
        let kind = kinds.and_then(Value::as_i64);
        let kind = kind.and_then(|it| parts.get(usize::try_from(it).ok()?));
        out.extend(corners.face(all, kind.copied().flatten()));
        return;
    }
    let kinds = kinds.and_then(Value::as_array);
    for (number, inner) in all.iter().enumerate() {
        let kinds = kinds.and_then(|them| them.get(number));
        faces(inner, kinds, parts, corners, depth + 1, out);
    }
}

fn part(kind: &str) -> Option<Part> {
    Some(match kind {
        "RoofSurface" | "OuterCeilingSurface" => Part::Roof,
        "WallSurface" | "OuterFloorSurface" => Part::Wall,
        "GroundSurface" => Part::Ground,
        "Window" | "Door" => Part::Opening,
        _ => return None,
    })
}

/// How fine a geometry is: `"2.2"` in newer files and 2 in older ones.
fn detail(geometry: &Value) -> f64 {
    let detail = geometry.get("lod");
    let words = detail
        .and_then(Value::as_str)
        .and_then(|it| it.parse().ok());
    words.or(detail.and_then(Value::as_f64)).unwrap_or(0.0)
}

/// Reads the things of one document.
fn objects(
    from: &Value,
    shared: &Value,
    left_out: &mut BTreeMap<String, usize>,
    things: &mut Vec<Thing<[f64; 3]>>,
) {
    let how = (from.get("transform")).or_else(|| shared.get("transform"));
    let corners = Corners {
        vertices: list(from, "vertices"),
        scale: three(how.and_then(|it| it.get("scale")), 1.0),
        moved: three(how.and_then(|it| it.get("translate")), 0.0),
    };
    // The parts of a building are beside it, and say what they are part of.
    let mut read: BTreeMap<&str, Thing<[f64; 3]>> = BTreeMap::new();
    let all = from.get("CityObjects").and_then(Value::as_map);
    for (id, object) in all.unwrap_or_default() {
        let kind = object.get("type").and_then(Value::as_str);
        let kind = kind.unwrap_or_default();
        if !TAKEN.iter().any(|taken| kind.starts_with(taken)) || kind.ends_with("Room") {
            *left_out.entry(kind.to_owned()).or_default() += 1;
            continue;
        }
        let geometries = list(object, "geometry");
        let outside = geometries.iter().filter(|it| detail(it) < BELOW_ROOMS);
        let finest = outside.max_by(|a, b| detail(a).total_cmp(&detail(b)));
        let mut found = Vec::new();
        if let Some(geometry) = finest {
            let semantics = geometry.get("semantics");
            let parts: Vec<Option<Part>> = (semantics.map(|it| list(it, "surfaces")))
                .unwrap_or_default()
                .iter()
                .map(|it| it.get("type").and_then(Value::as_str).and_then(part))
                .collect();
            let kinds = semantics.and_then(|it| it.get("values"));
            if let Some(boundaries) = geometry.get("boundaries") {
                faces(boundaries, kinds, &parts, &corners, 0, &mut found);
            }
        }
        let parent = list(object, "parents").first().and_then(Value::as_str);
        let whole = parent.unwrap_or(id);
        let thing = read.entry(whole).or_insert_with(|| Thing {
            name: whole.to_owned(),
            faces: Vec::new(),
        });
        thing.faces.append(&mut found);
    }
    things.extend(read.into_values().filter(|it| !it.faces.is_empty()));
}

/// Reads a CityJSON file.
pub(crate) fn read(bytes: &[u8]) -> Result<City, ModelError> {
    let parse = |bytes: &[u8]| {
        let read = NullCodec.decode_data(DataFormat::Json, bytes);
        read.map_err(|error| malformed(format!("it is no CityJSON: {error}")))
    };
    // With a line for each thing, the first says what holds for all.
    let whole = parse(bytes);
    let documents = match whole {
        Ok(document) => vec![document],
        Err(error) => {
            let lines = bytes.split(|it| *it == b'\n');
            let lines = lines.filter(|line| !line.trim_ascii().is_empty());
            let documents: Result<Vec<Value>, ModelError> = lines.map(parse).collect();
            documents.map_err(|_| error)?
        }
    };
    let first = documents.first().filter(|it| {
        let kind = it.get("type").and_then(Value::as_str);
        kind == Some("CityJSON")
    });
    let first = first.ok_or_else(|| malformed("there is no city model in it"))?;
    let mut city = City::default();
    let about = first.get("metadata");
    city.system = about
        .and_then(|it| it.get("referenceSystem")?.as_str())
        .map(str::to_owned);
    for path in [["pointOfContact", "contactName"], ["title", ""]] {
        let named = about.and_then(|it| match path {
            [name, ""] => it.get(name)?.as_str(),
            _ => it.get_path(&path)?.as_str(),
        });
        city.credits.extend(named.map(str::to_owned));
    }
    let mut left_out = BTreeMap::new();
    for document in &documents {
        objects(document, first, &mut left_out, &mut city.things);
    }
    for (kind, count) in left_out {
        city.notes.push(format!("{count} of {kind} are left out"));
    }
    Ok(city)
}
