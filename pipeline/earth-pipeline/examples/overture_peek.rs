//! Prints how many rows of an Overture collection touch an area, and a few
//! of them. `cargo run --release -p earth-pipeline --example overture_peek --
//! RELEASE COLLECTION WEST SOUTH EAST NORTH COLUMN...`

use earth_pipeline::sources::overture::{Box2, Overture};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

fn peek(arguments: &[String]) -> Result<String, String> {
    let [release, collection, west, south, east, north, columns @ ..] = arguments else {
        return Err(
            "usage: overture_peek RELEASE COLLECTION WEST SOUTH EAST NORTH COLUMN...".to_owned(),
        );
    };
    let number = |text: &String| {
        text.parse::<f64>()
            .map_err(|error| format!("{text}: {error}"))
    };
    let area = Box2 {
        west: number(west)?,
        south: number(south)?,
        east: number(east)?,
        north: number(north)?,
    };
    let names: Vec<&str> = columns.iter().map(String::as_str).collect();
    let rows = Overture::new(release, Path::new("data/cache")).rows(collection, &area, &names)?;
    let mut text = format!("{} rows\n", rows.len());
    // With PEEK_MATCH set, only rows that mention the text are shown, and
    // all of them, with their shapes decoded.
    let wanted = std::env::var("PEEK_MATCH").ok();
    let shown = rows
        .iter()
        .filter(|row| {
            wanted
                .as_ref()
                .is_none_or(|text| format!("{row:?}").contains(text.as_str()))
        })
        .take(if wanted.is_some() { usize::MAX } else { 12 });
    for row in shown {
        for (name, value) in row {
            if let (true, Some(bytes)) = (wanted.is_some(), value.as_bytes()) {
                text.push_str(&format!(
                    "  {name}: {:?}\n",
                    earth_pipeline::wkb::read(bytes)
                ));
                continue;
            }
            let mut shown = format!("{value:?}");
            if shown.len() > 400 {
                shown = shown.chars().take(400).collect();
            }
            text.push_str(&format!("  {name}: {shown}\n"));
        }
        text.push('\n');
    }
    Ok(text)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match peek(&arguments) {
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
