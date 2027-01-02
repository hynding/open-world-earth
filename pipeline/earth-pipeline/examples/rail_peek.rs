//! Writes the railways of an area as the map has them, one track a line: class, name, flags,
//! length in metres and points. With it come the stations, stops and platforms.
//! `cargo run --release -p earth-pipeline --example rail_peek -- RELEASE WEST SOUTH EAST NORTH`

use earth_pipeline::sources::overture::{Box2, Overture, collections, column};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

fn peek(arguments: &[String]) -> Result<String, String> {
    let [release, west, south, east, north] = arguments else {
        return Err("usage: rail_peek RELEASE WEST SOUTH EAST NORTH".to_owned());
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
    let overture = Overture::new(release, Path::new("data/cache"));
    let mut text = String::new();
    let mut put = |what: &str, row: &earth_pipeline::sources::overture::Row, names: &[&str]| {
        text.push_str(what);
        for name in names {
            let value = column(row, name);
            let shown = match value.and_then(|value| value.as_bytes()) {
                Some(bytes) => format!("{:?}", earth_pipeline::wkb::read(bytes)),
                None => format!("{value:?}"),
            };
            text.push('\t');
            text.push_str(&shown);
        }
        text.push('\n');
    };
    let names = ["class", "subclass", "names", "geometry"];
    let columns = ["subtype", "class", "subclass", "names", "geometry"];
    overture.each_group(collections::SEGMENTS, &area, &columns, &mut |rows| {
        for row in rows {
            if format!("{:?}", column(&row, "subtype")).contains("rail") {
                put("track", &row, &names);
            }
        }
    })?;
    let names = ["class", "names", "source_tags", "geometry"];
    overture.each_group(collections::INFRASTRUCTURE, &area, &names, &mut |rows| {
        for row in rows {
            if format!(
                "{:?}{:?}",
                column(&row, "class"),
                column(&row, "source_tags")
            )
            .contains("rail")
            {
                put("thing", &row, &names);
            }
        }
    })?;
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
