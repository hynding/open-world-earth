//! The atlas: the names and borders of the whole world, and the names of what is
//! built in full, so that a viewer in space can find a street in Santa Monica.

use crate::build::tile_path;
use crate::region::Region;
use crate::sources::natural_earth::{
    CITIES, COUNTRIES, COUNTRY_LINES, Feature, LANDS, NaturalEarth, SEAS, STATE_LINES, STATES,
};
use ow_built::{BuiltTile, Label, LabelKind};
use ow_geo::TileId;
use ow_viewer::{Atlas, AtlasArea, AtlasPlace, Border, BorderKind, PlaceKind};
use ow_world::TilesetIndex;
use std::collections::BTreeMap;
use std::path::Path;

/// The layer the atlas is kept as.
pub const LAYER: &str = "atlas";
/// The one tile it is.
pub const TILE: TileId = TileId {
    level: 0,
    x: 0,
    y: 0,
};
/// The zoom a thing is shown from whose table does not say.
const USUAL_ZOOM: f64 = 6.0;
/// Mountains, islands and seas that would only be shown from nearer than this zoom
/// are left out: there is no ground that fine to show them on.
const FINEST_LAND_ZOOM: f64 = 7.0;
/// Names of what is built in full come after those of the world: the zoom of the
/// most important, and how much each rank adds.
const LOCAL_ZOOM: f32 = 10.0;
const ZOOM_PER_RANK: f32 = 0.7;
/// How much sooner a name comes that is written twice as many times.
const ZOOM_PER_TWICE: f32 = 0.5;
/// Points of a border nearer to the line between their neighbours than this are left
/// out, in degrees: about 200 m, and the ground there is ten times as coarse.
const STRAIGHT_WITHIN_DEG: f64 = 0.002;

fn degrees_of(feature: &Feature, north: &str, east: &str) -> Option<(f64, f64)> {
    Some((feature.number(north)?, feature.number(east)?))
        .filter(|(north, east)| north.abs() <= 90.0 && east.abs() <= 180.0)
}

/// The middle of the largest ring of an area, as degrees north and east.
fn middle_of(feature: &Feature) -> Option<(f64, f64)> {
    let of_ring = |ring: &Vec<(f64, f64)>| {
        let (mut twice, mut east, mut north) = (0.0, 0.0, 0.0);
        for pair in ring.windows(2) {
            let [a, b] = pair else { continue };
            let cross = a.0 * b.1 - b.0 * a.1;
            twice += cross;
            east += (a.0 + b.0) * cross;
            north += (a.1 + b.1) * cross;
        }
        (twice.abs() > 1.0e-9).then(|| (twice.abs(), north / (3.0 * twice), east / (3.0 * twice)))
    };
    feature
        .parts
        .iter()
        .filter_map(of_ring)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, north, east)| (north, east))
}

/// A name with one space between its words, and in the usual letters when it is in capitals,
/// as the source writes those of oceans.
fn usual_letters(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let name = words.join(" ");
    if name.chars().any(char::is_lowercase) {
        return name;
    }
    let mut out = String::with_capacity(name.len());
    let mut starts = true;
    for letter in name.chars() {
        if starts {
            out.push(letter);
        } else {
            out.extend(letter.to_lowercase());
        }
        starts = !letter.is_alphanumeric();
    }
    out
}

fn place(
    feature: &Feature,
    kind: PlaceKind,
    within: &[&str],
    at: Option<(f64, f64)>,
    zoom: &str,
) -> Option<AtlasPlace> {
    let name = usual_letters(feature.text("name"));
    let (latitude_deg, longitude_deg) = at?;
    let mut said: Vec<&str> = Vec::new();
    for column in within {
        let text = feature.text(column);
        if !text.is_empty() && text != name && !said.contains(&text) {
            said.push(text);
        }
    }
    (!name.is_empty()).then(|| AtlasPlace {
        name,
        within: said.join(", "),
        kind,
        latitude_deg,
        longitude_deg,
        zoom: feature.number(zoom).unwrap_or(USUAL_ZOOM).clamp(0.0, 20.0) as f32,
        people: feature.number("pop_max").unwrap_or(0.0).max(0.0) as u32,
    })
}

fn places(source: &NaturalEarth) -> Result<Vec<AtlasPlace>, String> {
    let mut places = Vec::new();
    places.extend(source.layer(COUNTRIES)?.iter().filter_map(|country| {
        let at = degrees_of(country, "label_y", "label_x");
        place(country, PlaceKind::Country, &["continent"], at, "min_label")
    }));
    places.extend(source.layer(STATES)?.iter().filter_map(|state| {
        let at = degrees_of(state, "latitude", "longitude");
        place(state, PlaceKind::State, &["admin"], at, "min_label")
    }));
    places.extend(source.layer(CITIES)?.iter().filter_map(|city| {
        let kind = if city.text("featurecla") == "Admin-0 capital" {
            PlaceKind::Capital
        } else {
            PlaceKind::City
        };
        let at = degrees_of(city, "latitude", "longitude");
        place(city, kind, &["adm1name", "adm0name"], at, "min_zoom")
    }));
    for (layer, kind) in [(SEAS, PlaceKind::Sea), (LANDS, PlaceKind::Land)] {
        let near = |feature: &&Feature| {
            feature.number("min_label").unwrap_or(USUAL_ZOOM) <= FINEST_LAND_ZOOM
        };
        let read = source.layer(layer)?;
        places.extend(read.iter().filter(near).filter_map(|feature| {
            place(feature, kind, &["region"], middle_of(feature), "min_label")
        }));
    }
    Ok(places)
}

/// A line without the points that lie on it anyway.
fn straightened(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let along = (last.0 - first.0, last.1 - first.1);
    let long = along.0.hypot(along.1);
    let off = |point: &(f64, f64)| {
        let from = (point.0 - first.0, point.1 - first.1);
        if long < 1.0e-12 {
            from.0.hypot(from.1)
        } else {
            (from.0 * along.1 - from.1 * along.0).abs() / long
        }
    };
    let farthest = points
        .iter()
        .enumerate()
        .map(|(at, point)| (at, off(point)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    match farthest {
        Some((at, far)) if far > STRAIGHT_WITHIN_DEG && at > 0 && at + 1 < points.len() => {
            let (before, after) = (points.get(..=at), points.get(at..));
            let mut line = straightened(before.unwrap_or_default());
            line.pop();
            line.extend(straightened(after.unwrap_or_default()));
            line
        }
        _ => vec![*first, *last],
    }
}

fn borders(source: &NaturalEarth) -> Result<Vec<Border>, String> {
    let mut borders = Vec::new();
    for (layer, is_states) in [(COUNTRY_LINES, false), (STATE_LINES, true)] {
        for line in source.layer(layer)? {
            let said = line.text("featurecla");
            let kind = if is_states {
                BorderKind::States
            } else if said.starts_with("International") {
                BorderKind::Countries
            } else {
                BorderKind::Disputed
            };
            let zoom = line.number("min_zoom").unwrap_or(USUAL_ZOOM) as f32;
            borders.extend(line.parts.iter().map(|part| Border {
                kind,
                zoom,
                points_deg: straightened(part),
            }));
        }
    }
    borders.retain(|border| border.points_deg.len() > 1);
    Ok(borders)
}

fn kind_of(label: LabelKind) -> PlaceKind {
    match label {
        LabelKind::City | LabelKind::Neighbourhood => PlaceKind::Neighbourhood,
        LabelKind::Landmark | LabelKind::Water | LabelKind::Peak => PlaceKind::Landmark,
        LabelKind::Road => PlaceKind::Street,
    }
}

/// The names on the tiles of the finest level of the built layer below `out`, each
/// once: a street has its name written many times along it, and the one kept is the
/// one nearest to the middle of them all.
fn local_names(out: &Path, title: &str) -> Result<Vec<AtlasPlace>, String> {
    let index = out.join("built").join("base").join("index.txt");
    let Ok(text) = std::fs::read_to_string(&index) else {
        return Ok(Vec::new());
    };
    let index = TilesetIndex::parse(&text).map_err(|error| error.to_string())?;
    let mut named: BTreeMap<(String, PlaceKind), Vec<Label>> = BTreeMap::new();
    let mut listed = index.roots();
    while let Some(id) = listed.pop() {
        let children: Vec<TileId> = id
            .children()
            .into_iter()
            .flatten()
            .filter(|child| index.contains(*child))
            .collect();
        if !children.is_empty() {
            listed.extend(children);
            continue;
        }
        let path = tile_path(out, &index.layer, &index.state, id);
        let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let tile = BuiltTile::decode(&bytes).map_err(|error| error.to_string())?;
        for label in tile.labels {
            named
                .entry((label.text.clone(), kind_of(label.kind)))
                .or_default()
                .push(label);
        }
    }
    Ok(named
        .into_iter()
        .filter_map(|((name, kind), labels)| {
            let count = labels.len() as f64;
            let mean = |of: fn(&Label) -> f64| labels.iter().map(of).sum::<f64>() / count;
            let middle = (
                mean(|label| label.point.latitude_deg),
                mean(|label| label.point.longitude_deg),
            );
            let off = |label: &Label| {
                (label.point.latitude_deg - middle.0).hypot(label.point.longitude_deg - middle.1)
            };
            let nearest = labels.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
            let rank = labels.iter().map(|label| label.rank).min()?;
            Some(AtlasPlace {
                name,
                within: title.to_owned(),
                kind,
                latitude_deg: nearest.point.latitude_deg,
                longitude_deg: nearest.point.longitude_deg,
                // A long street has its name written many times along it.
                zoom: LOCAL_ZOOM + ZOOM_PER_RANK * f32::from(rank)
                    - ZOOM_PER_TWICE * (count as f32).log2(),
                people: 0,
            })
        })
        .collect())
}

/// The atlas of the world of `source` with the names that the built layer below `out`
/// has in `region`.
pub fn atlas(source: &NaturalEarth, region: &Region, out: &Path) -> Result<Atlas, String> {
    let mut found = places(source)?;
    let mut areas = Vec::new();
    if region.built.is_some() {
        found.extend(local_names(out, &region.title)?);
        let bounds = &region.bounds;
        areas.push(AtlasArea {
            name: region.title.clone(),
            edges_deg: [
                bounds.west_rad,
                bounds.south_rad,
                bounds.east_rad,
                bounds.north_rad,
            ]
            .map(f64::to_degrees),
        });
    }
    Ok(Atlas::new(found, borders(source)?, areas))
}

/// The index that says there is an atlas, with the credit that must be shown.
pub fn index(attribution: &str) -> TilesetIndex {
    let mut index = TilesetIndex::new(LAYER, "base", 0, attribution);
    index.add_range(TILE.level, TILE.x, TILE.y, TILE.x, TILE.y);
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_keeps_its_corners_and_loses_what_lies_between_them() {
        let mut points: Vec<(f64, f64)> = (0..=100).map(|at| (f64::from(at) * 0.1, 0.0)).collect();
        points.extend((1..=50).map(|at| (10.0, f64::from(at) * 0.1)));
        assert_eq!(
            straightened(&points),
            vec![(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)]
        );
        // A ring ends where it began.
        let ring = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 0.0)];
        assert_eq!(straightened(&ring), ring);
    }

    #[test]
    fn the_name_of_an_area_goes_in_the_middle_of_its_largest_part() {
        let square = |west: f64, south: f64, side: f64| {
            vec![
                (west, south),
                (west + side, south),
                (west + side, south + side),
                (west, south + side),
                (west, south),
            ]
        };
        let mut feature = Feature::default();
        feature.parts = vec![square(50.0, 50.0, 1.0), square(10.0, 20.0, 4.0)];
        let (north, east) = middle_of(&feature).unwrap();
        assert!((north - 22.0).abs() < 1e-9 && (east - 12.0).abs() < 1e-9);
    }

    #[test]
    fn names_in_capitals_are_written_as_others_are() {
        assert_eq!(usual_letters("SOUTHERN OCEAN"), "Southern Ocean");
        assert_eq!(usual_letters("Gulf of Oman"), "Gulf of Oman");
        assert_eq!(usual_letters("Washington,  D.C."), "Washington, D.C.");
    }
}
