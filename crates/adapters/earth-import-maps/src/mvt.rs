//! Reading the vector tiles of web maps (Mapbox Vector Tile, version 2): the
//! shapes of one kind of thing and what is said of each. Only areas are read.

use crate::malformed;
use ow_port_models::ModelError;
use std::collections::BTreeMap;

/// The most corners that the areas of one tile may have, and the most areas.
const MOST_CORNERS: usize = 2_000_000;
const MOST_AREAS: usize = 200_000;

/// What is said of a thing under one name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Said {
    Words(String),
    Number(f64),
}

/// An area: its edge first and the holes in it after, in the units of its tile
/// with the second number growing downwards.
pub(crate) type Area = Vec<Vec<(f64, f64)>>;

/// A thing with areas.
#[derive(Debug, Clone, Default)]
pub(crate) struct Feature {
    pub(crate) said: BTreeMap<String, Said>,
    pub(crate) areas: Vec<Area>,
}

/// The things of one kind in a tile.
#[derive(Debug, Clone, Default)]
pub(crate) struct Layer {
    pub(crate) name: String,
    /// How many units the tile is wide.
    pub(crate) extent: f64,
    pub(crate) features: Vec<Feature>,
}

/// One field of a message: its number and what is in it.
enum Field<'a> {
    Whole(u64, u64),
    Bytes(u64, &'a [u8]),
    Long(u64, [u8; 8]),
    Short(u64, [u8; 4]),
}

/// The fields of a message, one after the other.
struct Fields<'a>(&'a [u8]);

fn whole(bytes: &mut &[u8]) -> Option<u64> {
    let mut number = 0;
    for shift in (0..64).step_by(7) {
        let (byte, rest) = bytes.split_first()?;
        *bytes = rest;
        number |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(number);
        }
    }
    None
}

fn take<'a>(bytes: &mut &'a [u8], long: usize) -> Option<&'a [u8]> {
    let (taken, rest) = bytes.split_at_checked(long)?;
    *bytes = rest;
    Some(taken)
}

impl<'a> Fields<'a> {
    /// The next field, nothing at the end, and an error where it is spoiled.
    fn next(&mut self) -> Result<Option<Field<'a>>, ModelError> {
        if self.0.is_empty() {
            return Ok(None);
        }
        let bytes = &mut self.0;
        let field = (|| {
            let key = whole(bytes)?;
            let number = key >> 3;
            Some(match key & 7 {
                0 => Field::Whole(number, whole(bytes)?),
                1 => Field::Long(number, take(bytes, 8)?.try_into().ok()?),
                2 => {
                    let long = usize::try_from(whole(bytes)?).ok()?;
                    Field::Bytes(number, take(bytes, long)?)
                }
                5 => Field::Short(number, take(bytes, 4)?.try_into().ok()?),
                _ => return None,
            })
        })();
        field
            .map(Some)
            .ok_or_else(|| malformed("a tile of it is spoiled"))
    }
}

/// A number that may be below zero, as it is written.
fn signed(number: u64) -> i64 {
    (number >> 1) as i64 ^ -((number & 1) as i64)
}

fn value(bytes: &[u8]) -> Result<Option<Said>, ModelError> {
    let mut fields = Fields(bytes);
    let mut said = None;
    while let Some(field) = fields.next()? {
        said = match field {
            Field::Bytes(1, words) => {
                Some(Said::Words(String::from_utf8_lossy(words).into_owned()))
            }
            Field::Short(2, number) => Some(Said::Number(f32::from_le_bytes(number).into())),
            Field::Long(3, number) => Some(Said::Number(f64::from_le_bytes(number))),
            Field::Whole(4, number) => Some(Said::Number(number as i64 as f64)),
            Field::Whole(5 | 7, number) => Some(Said::Number(number as f64)),
            Field::Whole(6, number) => Some(Said::Number(signed(number) as f64)),
            _ => said,
        };
    }
    Ok(said)
}

/// The sum of a ring that is above zero where it is the edge of an area.
fn turns(ring: &[(f64, f64)]) -> f64 {
    let next = ring.iter().skip(1).chain(ring.first());
    ring.iter()
        .zip(next)
        .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
        .sum()
}

/// The areas that the commands of a shape draw.
fn areas(mut commands: &[u8], corners: &mut usize) -> Result<Vec<Area>, ModelError> {
    let wrong = || malformed("a shape in a tile of it is spoiled");
    let mut rings: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut ring: Vec<(f64, f64)> = Vec::new();
    let (mut x, mut y) = (0_i64, 0_i64);
    while !commands.is_empty() {
        let command = whole(&mut commands).ok_or_else(wrong)?;
        let count = command >> 3;
        match command & 7 {
            kind @ (1 | 2) => {
                // Each corner takes two bytes at least.
                if count > commands.len() as u64 {
                    return Err(wrong());
                }
                for _ in 0..count {
                    x = x.saturating_add(signed(whole(&mut commands).ok_or_else(wrong)?));
                    y = y.saturating_add(signed(whole(&mut commands).ok_or_else(wrong)?));
                    if kind == 1 {
                        ring.clear();
                    }
                    ring.push((x as f64, y as f64));
                    *corners += 1;
                    if *corners > MOST_CORNERS {
                        return Err(crate::too_large("too many corners in a tile"));
                    }
                }
            }
            7 => rings.push(std::mem::take(&mut ring)),
            _ => return Err(wrong()),
        }
    }
    let mut areas: Vec<Area> = Vec::new();
    for ring in rings {
        let turns = turns(&ring);
        if turns > 0.0 {
            areas.push(vec![ring]);
        } else if turns < 0.0
            && let Some(area) = areas.last_mut()
        {
            area.push(ring);
        }
    }
    Ok(areas)
}

/// The numbers of a list that is written as one field.
fn list(mut bytes: &[u8]) -> Option<Vec<usize>> {
    let mut all = Vec::new();
    while !bytes.is_empty() {
        all.push(usize::try_from(whole(&mut bytes)?).ok()?);
    }
    Some(all)
}

fn layer(bytes: &[u8], is_wanted: &dyn Fn(&str) -> bool) -> Result<Option<Layer>, ModelError> {
    let mut layer = Layer {
        extent: 4_096.0,
        ..Layer::default()
    };
    let (mut names, mut values, mut shapes) = (Vec::new(), Vec::new(), Vec::new());
    let mut fields = Fields(bytes);
    while let Some(field) = fields.next()? {
        match field {
            Field::Bytes(1, name) => layer.name = String::from_utf8_lossy(name).into_owned(),
            Field::Bytes(2, shape) => shapes.push(shape),
            Field::Bytes(3, name) => names.push(String::from_utf8_lossy(name).into_owned()),
            Field::Bytes(4, said) => values.push(said),
            Field::Whole(5, extent) => layer.extent = extent as f64,
            _ => {}
        }
    }
    if !is_wanted(&layer.name) || layer.extent < 1.0 {
        return Ok(None);
    }
    if shapes.len() > MOST_AREAS {
        return Err(crate::too_large("too many shapes in a tile"));
    }
    let values: Result<Vec<Option<Said>>, ModelError> = values.into_iter().map(value).collect();
    let values = values?;
    let mut corners = 0;
    for shape in shapes {
        let mut feature = Feature::default();
        let mut is_area = false;
        let mut fields = Fields(shape);
        let mut commands: &[u8] = &[];
        while let Some(field) = fields.next()? {
            match field {
                Field::Bytes(2, tags) => {
                    let tags = list(tags).unwrap_or_default();
                    let (pairs, _) = tags.as_chunks::<2>();
                    for [name, value] in pairs {
                        let value = values.get(*value).cloned().flatten();
                        if let (Some(name), Some(value)) = (names.get(*name), value) {
                            feature.said.insert(name.clone(), value);
                        }
                    }
                }
                Field::Whole(3, kind) => is_area = kind == 3,
                Field::Bytes(4, shape) => commands = shape,
                _ => {}
            }
        }
        if is_area {
            feature.areas = areas(commands, &mut corners)?;
            layer.features.push(feature);
        }
    }
    Ok(Some(layer))
}

/// The layers of a tile whose names are wanted.
pub(crate) fn layers(
    bytes: &[u8],
    is_wanted: &dyn Fn(&str) -> bool,
) -> Result<Vec<Layer>, ModelError> {
    let mut layers = Vec::new();
    let mut fields = Fields(bytes);
    while let Some(field) = fields.next()? {
        if let Field::Bytes(3, bytes) = field {
            layers.extend(layer(bytes, is_wanted)?);
        }
    }
    Ok(layers)
}
