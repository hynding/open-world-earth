//! Prints the detailed and the global height along a line from the land
//! out to sea, to show how each source treats the water.
//! `cargo run --release -p earth-pipeline --example shore_peek -- LAT LON
//! HEADING_DEG STEP_M COUNT`

use earth_pipeline::sources::terrarium::Terrarium;
use earth_pipeline::sources::usgs::{Elevation, Heights};
use ow_geo::GeoRect;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

fn peek(arguments: &[String]) -> Result<String, String> {
    let numbers: Vec<f64> = arguments
        .iter()
        .map(|text| {
            text.parse::<f64>()
                .map_err(|error| format!("{text}: {error}"))
        })
        .collect::<Result<_, _>>()?;
    let [latitude, longitude, heading, step_m, count] = numbers.as_slice() else {
        return Err("usage: shore_peek LAT LON HEADING_DEG STEP_M COUNT".to_owned());
    };
    let cache = Path::new("data/cache");
    let area = GeoRect::from_degrees(
        longitude - 0.2,
        latitude - 0.2,
        longitude + 0.2,
        latitude + 0.2,
    );
    let tiles = [
        "n35w119@2024-02-07".to_owned(),
        "n34w119@2019-09-17".to_owned(),
    ];
    let elevation = Elevation::load(&tiles, cache, &area).map_err(|error| error.to_string())?;
    let terrarium = Terrarium::new(cache);
    let metres_per_degree = 111_320.0;
    let (sin, cos) = heading.to_radians().sin_cos();
    let mut text = String::from("metres  detailed  global\n");
    for index in 0..*count as u32 {
        let along = f64::from(index) * step_m;
        let lat = latitude + along * cos / metres_per_degree;
        let lon = longitude + along * sin / (metres_per_degree * latitude.to_radians().cos());
        text.push_str(&format!(
            "{along:6.0}  {:8}  {:6.1}\n",
            elevation
                .sample(lat, lon)
                .map_or("none".to_owned(), |height| format!("{height:.2}")),
            terrarium.sample(lat, lon, 12)
        ));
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
