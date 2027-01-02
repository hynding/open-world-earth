//! The record of what a build was made from.

use crate::built::Summary;
use crate::limits::Found;
use crate::region::Region;
use crate::sources::SourceRecord;
use ow_null::NullCodec;
use ow_port_codec::{CodecPort, DataFormat, Value};
use ow_terrain::TERRAIN_TILE_FORMAT_VERSION;

/// The licence the built tiles are published under. It follows from the
/// project's decision to publish baked map data under ODbL.
pub const TILE_LICENCE: &str = "ODbL 1.0";

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn source_value(source: &SourceRecord) -> Value {
    Value::Map(vec![
        ("layer".to_owned(), text(&source.layer)),
        ("name".to_owned(), text(&source.name)),
        ("version".to_owned(), text(&source.version)),
        (
            "date".to_owned(),
            source.date.as_deref().map_or(Value::Null, text),
        ),
        ("licence".to_owned(), text(&source.licence)),
        ("attribution".to_owned(), text(&source.attribution)),
        (
            "urls".to_owned(),
            Value::Array(source.urls.iter().map(|url| text(url)).collect()),
        ),
    ])
}

/// The credit line shown in the client: every source's attribution.
pub fn attribution(sources: &[SourceRecord]) -> String {
    // Several sources of one kind, such as neighbouring scenes, are
    // credited once.
    let mut lines: Vec<&str> = Vec::new();
    for source in sources {
        if !lines.contains(&source.attribution.as_str()) {
            lines.push(&source.attribution);
        }
    }
    lines.join(". ")
}

/// Checks the rules every source must meet. Returns what is wrong.
pub fn problems(region: &Region, sources: &[SourceRecord]) -> Vec<String> {
    let mut problems = Vec::new();
    for source in sources {
        if source.licence.trim().is_empty() {
            problems.push(format!("{} has no licence", source.name));
        }
        if source.attribution.trim().is_empty() {
            problems.push(format!("{} has no attribution", source.name));
        }
        // Dates are YYYY-MM-DD, which compare correctly as text. All but
        // the heights and the colours of the rest of the world show what the fire changed.
        if let (
            Some(limit),
            "elevation" | "imagery" | "built" | "sea floor" | "survey" | "geology",
        ) = (&region.snapshot_before, source.layer.as_str())
        {
            match &source.date {
                Some(date) if date.as_str() < limit.as_str() => {}
                Some(date) => problems.push(format!(
                    "{} is dated {date}, not before {limit}",
                    source.name
                )),
                // A region that is begun by the tool takes the newest heights there are.
                None if source.layer == "elevation" => {}
                None => problems.push(format!(
                    "{} has no date to check against {limit}",
                    source.name
                )),
            }
        }
    }
    problems
}

/// The manifest as JSON text.
pub fn to_json(
    region: &Region,
    sources: &[SourceRecord],
    tile_count: u64,
    finest_level: u8,
    built: Option<&Summary>,
    found: &[Found],
) -> Result<String, String> {
    let count = |value: usize| Value::Int(i64::try_from(value).unwrap_or(i64::MAX));
    let built = built.map_or(Value::Null, |built| {
        Value::Map(vec![
            ("tiles".to_owned(), count(built.tiles)),
            (
                "bytes".to_owned(),
                Value::Int(i64::try_from(built.bytes).unwrap_or(i64::MAX)),
            ),
            (
                "buildings_in_source".to_owned(),
                count(built.buildings_in_source),
            ),
            ("buildings".to_owned(), count(built.buildings)),
            (
                "buildings_with_height_from_source".to_owned(),
                count(built.buildings_with_height),
            ),
            (
                "buildings_measured".to_owned(),
                count(built.buildings_measured),
            ),
            (
                "buildings_left_out_as_gone".to_owned(),
                count(built.buildings_absent),
            ),
            (
                "buildings_added_as_measured".to_owned(),
                count(built.buildings_added),
            ),
            ("trees_measured".to_owned(), count(built.trees_measured)),
            ("roads_in_source".to_owned(), count(built.roads_in_source)),
            (
                "roads_left_out_as_tunnels_or_ferries".to_owned(),
                count(built.roads_left_out),
            ),
            ("roads".to_owned(), count(built.roads)),
            ("trees".to_owned(), count(built.trees)),
            ("names".to_owned(), count(built.labels)),
            ("piers".to_owned(), count(built.piers)),
            ("street_things".to_owned(), count(built.standing)),
        ])
    });
    let [heights, roofs, trees] = if region.survey.is_some() {
        [
            "Building heights are measured from the air, and from the source or the outline's area where trees hide the roof.",
            "Roofs slope, have gables or are flat as measured, unless the source says otherwise.",
            "Trees stand where one was measured, as high and wide as it was, the largest of each hectare; their species are guessed from the street or the neighbourhood.",
        ]
    } else {
        [
            "Building heights missing from the source are estimated from the outline's area.",
            "Roof shapes missing from the source are guessed for small rectangular houses.",
            "Trees are placed where the ground picture is dark green near buildings; they are not surveyed.",
        ]
    };
    let manifest = Value::Map(vec![
        ("region".to_owned(), text(&region.name)),
        ("title".to_owned(), text(&region.title)),
        (
            "snapshot_before".to_owned(),
            region.snapshot_before.as_deref().map_or(Value::Null, text),
        ),
        (
            "tile_format_version".to_owned(),
            Value::Int(i64::from(TERRAIN_TILE_FORMAT_VERSION)),
        ),
        (
            "tile_count".to_owned(),
            Value::Int(i64::try_from(tile_count).unwrap_or(i64::MAX)),
        ),
        (
            "finest_level".to_owned(),
            Value::Int(i64::from(finest_level)),
        ),
        ("tile_licence".to_owned(), text(TILE_LICENCE)),
        ("attribution".to_owned(), text(&attribution(sources))),
        ("built".to_owned(), built),
        (
            "guessed_or_out".to_owned(),
            Value::Map(
                found
                    .iter()
                    .map(|(name, share)| ((*name).to_owned(), Value::Float(*share)))
                    .collect(),
            ),
        ),
        (
            "notes".to_owned(),
            Value::Array(vec![
                text(heights),
                text(roofs),
                text(trees),
                text("Heights above sea level are used as heights above the WGS 84 ellipsoid."),
                text(if region.sea_floor.is_some() {
                    "The sea floor in the detailed area is as it was measured, and modelled from the distance to the shore where it was not. It rises back to the surface at the edge of the detailed area."
                } else {
                    "The sea floor in the detailed area is modelled from the distance to the shore, not surveyed: 3 m deeper for every 100 m out to 300 m, then 0.8 m for every 100 m. It rises back to the surface at the edge of the detailed area."
                }),
                text("Elsewhere, ground below sea level is drawn as the sea surface."),
                text("Ground colour outside the imagery is drawn from heights, not photographed."),
            ]),
        ),
        (
            "sources".to_owned(),
            Value::Array(sources.iter().map(source_value).collect()),
        ),
    ]);
    let bytes = NullCodec
        .encode_data(DataFormat::Json, &manifest)
        .map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region() -> Region {
        Region::parse(include_str!(
            "../../../regions/santa-monica-palisades.region"
        ))
        .unwrap()
    }

    fn imagery(date: Option<&str>) -> SourceRecord {
        SourceRecord {
            layer: "imagery".to_owned(),
            name: "Scene".to_owned(),
            version: "v".to_owned(),
            date: date.map(str::to_owned),
            licence: "open".to_owned(),
            attribution: "Imagery: someone".to_owned(),
            urls: vec!["https://example.org/scene".to_owned()],
        }
    }

    #[test]
    fn sources_with_one_credit_are_credited_once() {
        let mut other = imagery(Some("2024-09-04"));
        other.attribution = "Heights: someone else".to_owned();
        let scene = imagery(Some("2024-09-04"));
        let credit = attribution(&[scene.clone(), other, scene.clone()]);
        assert_eq!(
            credit,
            format!("{}. Heights: someone else", scene.attribution)
        );
    }

    #[test]
    fn imagery_must_be_dated_before_the_snapshot() {
        assert!(problems(&region(), &[imagery(Some("2024-09-04"))]).is_empty());
        assert_eq!(problems(&region(), &[imagery(Some("2025-01-01"))]).len(), 1);
        assert_eq!(problems(&region(), &[imagery(Some("2025-03-09"))]).len(), 1);
        assert_eq!(problems(&region(), &[imagery(None)]).len(), 1);
    }

    #[test]
    fn built_data_must_be_dated_before_the_snapshot_too() {
        let mut source = imagery(Some("2024-12-18"));
        source.layer = "built".to_owned();
        assert!(problems(&region(), std::slice::from_ref(&source)).is_empty());
        source.date = Some("2025-02-19".to_owned());
        assert_eq!(problems(&region(), &[source]).len(), 1);
    }

    #[test]
    fn every_source_needs_a_licence_and_a_credit() {
        let mut source = imagery(Some("2024-01-01"));
        source.licence = " ".to_owned();
        source.attribution = String::new();
        assert_eq!(problems(&region(), &[source]).len(), 2);
    }

    #[test]
    fn the_manifest_is_json_that_reads_back() {
        let sources = [imagery(Some("2024-09-04"))];
        let json = to_json(&region(), &sources, 4321, 15, None, &[("tops-out", 0.25)]).unwrap();
        let value = NullCodec
            .decode_data(DataFormat::Json, json.as_bytes())
            .unwrap();
        assert_eq!(value.get("tile_count").and_then(Value::as_i64), Some(4321));
        assert_eq!(
            value
                .get("guessed_or_out")
                .and_then(|it| it.get("tops-out")?.as_f64()),
            Some(0.25)
        );
        assert_eq!(
            value.get("tile_licence").and_then(Value::as_str),
            Some(TILE_LICENCE)
        );
        assert_eq!(
            value.get("attribution").and_then(Value::as_str),
            Some("Imagery: someone")
        );
    }
}
