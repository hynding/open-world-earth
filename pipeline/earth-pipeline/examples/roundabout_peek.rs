//! Lists the closed rings of streets in an area, to find its roundabouts.
//! `cargo run --release -p earth-pipeline --example roundabout_peek -- WEST SOUTH EAST NORTH`

use earth_pipeline::sources::overture::{Box2, Overture, collections, column};
use earth_table_parquet::Value;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

type At = (f64, f64);

/// The longest ring that is listed, in metres.
const LONGEST_M: f64 = 400.0;

fn metres(a: At, b: At) -> At {
    let east = 111_320.0 * a.1.to_radians().cos();
    ((b.0 - a.0) * east, (b.1 - a.1) * 111_320.0)
}

fn long_m(line: &[At]) -> f64 {
    line.windows(2)
        .map(|pair| metres(pair[0], pair[1]))
        .map(|(x, y)| x.hypot(y))
        .sum()
}

/// The area of a ring in square metres, more than 0 for one that runs against the clock.
fn area_m2(line: &[At]) -> f64 {
    let origin = line[0];
    line.windows(2)
        .map(|pair| (metres(origin, pair[0]), metres(origin, pair[1])))
        .map(|(a, b)| (a.0 * b.1 - b.0 * a.1) * 0.5)
        .sum()
}

fn list(arguments: &[String]) -> Result<String, String> {
    let sides: Vec<f64> = arguments
        .iter()
        .map(|text| text.parse().map_err(|error| format!("{text}: {error}")))
        .collect::<Result<_, _>>()?;
    let [west, south, east, north] = *sides.as_slice() else {
        return Err("usage: roundabout_peek WEST SOUTH EAST NORTH".to_owned());
    };
    let area = Box2 {
        west,
        south,
        east,
        north,
    };
    let overture = Overture::new("2024-12-18-0", Path::new("data/cache"));
    let rows = overture.rows(
        collections::SEGMENTS,
        &area,
        &[
            "geometry",
            "subtype",
            "class",
            "names",
            "access_restrictions",
        ],
    )?;
    let mut lines: Vec<(Vec<At>, String)> = Vec::new();
    for row in &rows {
        let text = |name: &str| match column(row, name) {
            Some(Value::Text(text)) => text.as_str(),
            _ => "",
        };
        if text("subtype") != "road"
            || matches!(
                text("class"),
                "footway" | "path" | "pedestrian" | "steps" | "track" | "cycleway" | "bridleway"
            )
        {
            continue;
        }
        let Some(bytes) = column(row, "geometry").and_then(|value| value.as_bytes()) else {
            continue;
        };
        let shape = format!("{:?}", column(row, "access_restrictions"));
        let one_way = shape.contains("backward") || shape.contains("forward");
        if let Some(earth_pipeline::wkb::Shape::Lines(parts)) = earth_pipeline::wkb::read(bytes) {
            for part in parts {
                lines.push((
                    part,
                    format!("{}{}", text("class"), if one_way { " one-way" } else { "" }),
                ));
            }
        }
    }
    let key = |at: At| ((at.0 * 1e7).round() as i64, (at.1 * 1e7).round() as i64);
    let mut from: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, (line, _)) in lines.iter().enumerate() {
        from.entry(key(line[0])).or_default().push(index);
    }
    let mut out = format!("{} streets\n", lines.len());
    let mut known = std::collections::BTreeSet::new();
    for start in 0..lines.len() {
        // Every chain of streets, each from the end of the one before, that comes back.
        let mut open = vec![vec![start]];
        while let Some(chain) = open.pop() {
            let ring: Vec<At> = chain
                .iter()
                .flat_map(|index| lines[*index].0.clone())
                .collect();
            if long_m(&ring) > LONGEST_M {
                continue;
            }
            if key(ring[0]) == key(ring[ring.len() - 1]) {
                let round = 4.0 * std::f64::consts::PI * area_m2(&ring) / long_m(&ring).powi(2);
                let mut set = chain.clone();
                set.sort_unstable();
                if round.abs() > 0.6 && known.insert(set) {
                    out.push_str(&format!(
                        "{:.6},{:.6} long {:.0} m round {round:.2} of {}: {:?}\n",
                        ring[0].1,
                        ring[0].0,
                        long_m(&ring),
                        chain.len(),
                        chain
                            .iter()
                            .map(|index| lines[*index].1.as_str())
                            .collect::<Vec<_>>()
                    ));
                }
                continue;
            }
            if chain.len() < 8 {
                let ends = key(ring[ring.len() - 1]);
                for next in from.get(&ends).into_iter().flatten() {
                    if !chain.contains(next) {
                        open.push(chain.iter().copied().chain([*next]).collect());
                    }
                }
            }
        }
    }
    Ok(out)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match list(&arguments) {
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
