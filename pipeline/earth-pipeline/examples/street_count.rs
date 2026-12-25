//! Counts what the map knows to stand along the streets, by kind.
//! `cargo run -p earth-pipeline --example street_count -- WEST SOUTH EAST NORTH`

use earth_pipeline::sources::overture::{Box2, Overture, collections, column};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

fn count(arguments: &[String]) -> Result<String, String> {
    let sides: Vec<f64> = arguments
        .iter()
        .map(|text| text.parse().map_err(|error| format!("{text}: {error}")))
        .collect::<Result<_, _>>()?;
    let [west, south, east, north] = *sides.as_slice() else {
        return Err("usage: street_count WEST SOUTH EAST NORTH".to_owned());
    };
    let area = Box2 {
        west,
        south,
        east,
        north,
    };
    let overture = Overture::new("2024-12-18-0", Path::new("data/cache"));
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for row in overture.rows(
        collections::INFRASTRUCTURE,
        &area,
        &["geometry", "subtype", "class"],
    )? {
        let kind = format!("{:?} {:?}", column(&row, "subtype"), column(&row, "class"));
        *kinds.entry(kind).or_default() += 1;
    }
    Ok(kinds
        .iter()
        .map(|(kind, many)| format!("{many:6}  {kind}\n"))
        .collect())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match count(&arguments) {
        Ok(text) => {
            let _ = write!(std::io::stdout(), "{text}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}");
            ExitCode::FAILURE
        }
    }
}
