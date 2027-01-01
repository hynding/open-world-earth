//! Buildings out of a web map in a PMTiles file: their footprints, drawn up to
//! the height the map gives them.

use crate::faces::{Builder, Face, Ground, Part, Thing};
use crate::mvt::{Area, Feature, Said, layers};
use crate::pmtiles::{Archive, Tile};
use crate::{malformed, too_large};
use ow_geo::Geodetic;
use ow_math::DVec3;
use ow_null::NullCodec;
use ow_port_codec::{CodecPort, DataFormat, Value};
use ow_port_import::{Around, ImportAsk, ImportFormat, ImportPort, Imported, SourceFiles};
use ow_port_models::ModelError;
use std::f64::consts::{PI, TAU};

/// The names that maps give their buildings: Protomaps, OpenMapTiles and
/// Overture Maps.
const BUILDINGS: [&str; 3] = ["buildings", "building", "building_part"];
/// What they call the height of one and where it begins, in metres.
const HEIGHTS: [&str; 2] = ["height", "render_height"];
const FROM: [&str; 2] = ["min_height", "render_min_height"];
/// What they call the number of its floors.
const FLOORS: [&str; 3] = ["num_floors", "building:levels", "levels"];
/// How high a floor is, and a building of which nothing is said, in metres.
const FLOOR_M: f64 = 3.2;
const USUAL_M: f64 = 5.0;
/// The highest that is believed, in metres.
const HIGHEST_M: f64 = 1_000.0;
/// How many tiles are read at most, and how far round a place they may be, in
/// metres.
const MOST_TILES: u32 = 256;
const MOST_WITHIN_M: f64 = 20_000.0;
/// How long a degree of latitude is, in metres, at most.
const DEGREE_M: f64 = 111_700.0;
/// The farthest from the equator that web maps reach, in degrees.
const FARTHEST_DEG: f64 = 85.0;

/// The import adapter for PMTiles.
#[derive(Debug, Default, Clone, Copy)]
pub struct MapTiles;

fn number(feature: &Feature, names: &[&str]) -> Option<f64> {
    names
        .iter()
        .find_map(|name| match feature.said.get(*name)? {
            Said::Number(number) => Some(*number).filter(|it| it.is_finite()),
            Said::Words(words) => words.trim_end_matches('m').trim().parse().ok(),
        })
}

/// Cuts off what of a ring is beyond a line: `inside` gives how far within it a
/// corner is.
fn cut(ring: &[(f64, f64)], inside: impl Fn((f64, f64)) -> f64) -> Vec<(f64, f64)> {
    let mut left = Vec::with_capacity(ring.len() + 4);
    let before = ring.last().into_iter().chain(ring);
    for (from, to) in before.zip(ring) {
        let (a, b) = (inside(*from), inside(*to));
        if (a < 0.0) != (b < 0.0) {
            let along = a / (a - b);
            left.push((
                from.0 + (to.0 - from.0) * along,
                from.1 + (to.1 - from.1) * along,
            ));
        }
        if b >= 0.0 {
            left.push(*to);
        }
    }
    left
}

/// What of an area is in its tile. Tiles hold a little of what is round them,
/// which would be there twice.
fn within_tile(area: &Area, extent: f64) -> Area {
    let rings = area.iter().map(|ring| {
        let ring = cut(ring, |(x, _)| x);
        let ring = cut(&ring, |(x, _)| extent - x);
        let ring = cut(&ring, |(_, y)| y);
        cut(&ring, |(_, y)| extent - y)
    });
    rings.filter(|ring| ring.len() >= 3).collect()
}

/// A building from its footprint, which is in metres east and south.
fn upright(area: &[Vec<DVec3>], from: f64, to: f64) -> Vec<Face<DVec3>> {
    let raised = |at: &DVec3, height: f64| DVec3::new(at.x, at.y + height, at.z);
    let mut faces = Vec::new();
    // Seen from above with north up, an edge in a tile runs clockwise and a hole
    // the other way. The roof is then seen from above the other way round.
    faces.push(Face {
        part: Some(Part::Roof),
        rings: (area.iter())
            .map(|ring| ring.iter().rev().map(|at| raised(at, to)).collect())
            .collect(),
    });
    for ring in area {
        let next = ring.iter().skip(1).chain(ring.first());
        for (a, b) in ring.iter().zip(next) {
            faces.push(Face {
                part: Some(Part::Wall),
                rings: vec![vec![
                    raised(a, from),
                    raised(a, to),
                    raised(b, to),
                    raised(b, from),
                ]],
            });
        }
    }
    faces
}

impl ImportPort for MapTiles {
    fn formats(&self) -> Vec<ImportFormat> {
        vec![ImportFormat {
            name: "PMTiles".to_owned(),
            extensions: vec!["pmtiles".to_owned()],
        }]
    }

    fn import(
        &self,
        files: &dyn SourceFiles,
        name: &str,
        ask: &ImportAsk,
    ) -> Result<Imported, ModelError> {
        let archive = Archive::open(files, name)?;
        // A map of a small part of the world may be wanted whole.
        let around = ask.around.unwrap_or_else(|| {
            let [west, south, east, north] = archive.ends;
            let up = (north - south) * 0.5 * DEGREE_M;
            let along = (east - west) * 0.5 * DEGREE_M;
            Around {
                latitude_deg: (south + north) * 0.5,
                longitude_deg: (west + east) * 0.5,
                within_m: up.hypot(along),
            }
        });
        if !(around.latitude_deg.abs() < FARTHEST_DEG
            && around.longitude_deg.abs() <= 180.0
            && (0.0..=MOST_WITHIN_M).contains(&around.within_m))
        {
            return Err(too_large(format!(
                "farther round than {MOST_WITHIN_M} m, or near a pole: say which part of the map is wanted"
            )));
        }
        let ground = Ground::of(&around);

        // Which tiles of the finest level are round the place.
        let level = archive.finest;
        let side = f64::from(1_u32 << level);
        let east = |longitude: f64| (longitude + 180.0) / 360.0 * side;
        let south = |latitude: f64| {
            let latitude = latitude.to_radians();
            (1.0 - latitude.tan().asinh() / PI) * 0.5 * side
        };
        let up = around.within_m / DEGREE_M;
        let along = up / around.latitude_deg.to_radians().cos();
        let tile = |at: f64| at.floor().clamp(0.0, side - 1.0) as u32;
        let columns =
            tile(east(around.longitude_deg - along))..=tile(east(around.longitude_deg + along));
        let rows = tile(south(around.latitude_deg + up))..=tile(south(around.latitude_deg - up));
        let count = |it: &std::ops::RangeInclusive<u32>| it.end() - it.start() + 1;
        if count(&columns).saturating_mul(count(&rows)) > MOST_TILES {
            return Err(too_large(
                "more tiles than are read at once: take a smaller part",
            ));
        }

        let mut builder = Builder::new(ask.limits);
        let (mut found, mut guessed) = (0_usize, 0_usize);
        for (x, y) in columns.flat_map(|x| rows.clone().map(move |y| (x, y))) {
            let Some(bytes) = archive.tile(Tile { level, x, y })? else {
                continue;
            };
            let is_building = |name: &str| BUILDINGS.contains(&name);
            for layer in layers(&bytes, &is_building)? {
                let place = |(along, down): (f64, f64)| {
                    let east = (f64::from(x) + along / layer.extent) / side;
                    let south = (f64::from(y) + down / layer.extent) / side;
                    let latitude = (PI - TAU * south).sinh().atan();
                    ground.place(&Geodetic::new(latitude, TAU * east - PI, 0.0))
                };
                for feature in &layer.features {
                    let height = number(feature, &HEIGHTS)
                        .or_else(|| number(feature, &FLOORS).map(|it| it * FLOOR_M))
                        .filter(|it| *it > 0.0);
                    guessed += usize::from(height.is_none());
                    let to = height.unwrap_or(USUAL_M).min(HIGHEST_M);
                    let from = number(feature, &FROM).unwrap_or(0.0).clamp(0.0, to);
                    let mut faces = Vec::new();
                    for area in &feature.areas {
                        let area: Vec<Vec<DVec3>> = (within_tile(area, layer.extent).iter())
                            .map(|ring| ring.iter().map(|at| place(*at)).collect())
                            .collect();
                        let first = area.first().and_then(|ring| ring.first());
                        let is_near = first.is_some_and(|at| {
                            crate::faces::along_the_ground(*at) <= around.within_m
                        });
                        if is_near {
                            faces.extend(upright(&area, from, to));
                        }
                    }
                    if !faces.is_empty() {
                        found += 1;
                    }
                    let name = match feature.said.get("name") {
                        Some(Said::Words(name)) => name.clone(),
                        _ => String::new(),
                    };
                    builder.add(&Thing { name, faces })?;
                }
            }
        }
        if found == 0 {
            return Err(malformed("the map has no buildings there"));
        }
        let about = NullCodec.decode_data(DataFormat::Json, &archive.about()?);
        let credit = about.ok().and_then(|it| {
            let credit = it.get("attribution").and_then(Value::as_str);
            credit.map(without_marks)
        });
        let mut notes = vec![format!("{found} buildings, whose roofs are flat")];
        if guessed > 0 {
            notes.push(format!(
                "of {guessed} the map does not say how high they are"
            ));
        }
        Ok(Imported {
            model: builder.finish(),
            origin: Some(ground.origin),
            credits: credit.into_iter().filter(|it| !it.is_empty()).collect(),
            notes,
        })
    }
}

/// Words without the marks of a web page, in which maps say who made them.
fn without_marks(words: &str) -> String {
    let mut is_mark = false;
    let plain = words.chars().filter(|letter| {
        let is_shown = !is_mark && *letter != '<';
        is_mark = *letter == '<' || is_mark && *letter != '>';
        is_shown
    });
    plain.collect::<String>().replace("&copy;", "©")
}
