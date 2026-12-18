//! The pipeline's command line.
//!
//! ```text
//! earth-pipeline build --region FILE [--cache DIR] [--out DIR] [--threads N] [--finest-level N]
//! earth-pipeline validate [--out DIR]
//! ```

use earth_pipeline::build::{Sources, terrarium_tiles_for, tile_path};
use earth_pipeline::fetch::{Download, fetch_all};
use earth_pipeline::manifest;
use earth_pipeline::plan::{FINEST_LEVEL, FIRST_DETAILED_LEVEL, plan, tiles_of};
use earth_pipeline::region::Region;
use earth_pipeline::sources::SourceRecord;
use earth_pipeline::sources::sentinel2::{self, Scene};
use earth_pipeline::sources::terrarium::{self, Terrarium};
use earth_pipeline::sources::usgs::{self, Elevation};
use earth_pipeline::validate::validate;
use ow_geo::TileId;
use ow_world::TilesetIndex;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const USAGE: &str = "usage:
  earth-pipeline build --region FILE [--cache DIR] [--out DIR] [--threads N] [--finest-level N]
  earth-pipeline validate [--out DIR]";
/// Where downloads are kept unless `--cache` says otherwise.
const DEFAULT_CACHE: &str = "data/cache";
/// Where tiles are written unless `--out` says otherwise.
const DEFAULT_OUT: &str = "data/tiles";
/// The name of the index file within a layer's folder.
const INDEX_FILE: &str = "index.txt";

fn say(line: &str) {
    // Losing a progress line is no reason to stop a build.
    let _ = writeln!(std::io::stdout(), "{line}");
}

/// Splits `--key value` pairs after the command.
fn options(arguments: &[String]) -> Result<HashMap<String, String>, String> {
    let mut options = HashMap::new();
    let mut rest = arguments.iter();
    while let Some(key) = rest.next() {
        let name = key
            .strip_prefix("--")
            .ok_or_else(|| format!("unexpected {key}"))?;
        let value = rest.next().ok_or_else(|| format!("{key} needs a value"))?;
        options.insert(name.to_owned(), value.clone());
    }
    Ok(options)
}

fn index_path(out: &Path, index: &TilesetIndex) -> PathBuf {
    out.join(&index.layer).join(&index.state).join(INDEX_FILE)
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
}

/// The detailed sources named by the region file, checked and recorded.
struct Chosen {
    elevation_tiles: Vec<String>,
    scene_path: String,
    records: Vec<SourceRecord>,
}

fn choose_sources(region: &Region, cache: &Path) -> Result<Chosen, String> {
    if region.elevation.kind != "usgs-3dep-13" {
        return Err(format!(
            "elevation source {} is not supported",
            region.elevation.kind
        ));
    }
    if region.imagery.kind != "sentinel-2-l2a" {
        return Err(format!(
            "imagery source {} is not supported",
            region.imagery.kind
        ));
    }
    if region.global_elevation.kind != "terrarium" {
        return Err(format!(
            "global elevation source {} is not supported",
            region.global_elevation.kind
        ));
    }
    let [scene_path, date] = &region.imagery.arguments[..] else {
        return Err("the imagery line needs a scene path and a date".to_owned());
    };
    let elevation_tiles = region.elevation.arguments.clone();
    if elevation_tiles.is_empty() {
        return Err("the elevation line names no tiles".to_owned());
    }
    let records = vec![
        usgs::record(&elevation_tiles, cache),
        sentinel2::record(scene_path, date, cache),
        terrarium::record(),
    ];
    let problems = manifest::problems(region, &records);
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(Chosen {
        elevation_tiles,
        scene_path: scene_path.clone(),
        records,
    })
}

fn build(options: &HashMap<String, String>) -> Result<(), String> {
    let region_path = options.get("region").ok_or("build needs --region")?;
    let cache = PathBuf::from(options.get("cache").map_or(DEFAULT_CACHE, String::as_str));
    let out = PathBuf::from(options.get("out").map_or(DEFAULT_OUT, String::as_str));
    let threads = match options.get("threads") {
        Some(text) => text
            .parse::<usize>()
            .ok()
            .filter(|count| *count > 0)
            .ok_or("--threads needs a whole number above zero")?,
        None => std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
    };
    let finest_level = match options.get("finest-level") {
        Some(text) => text
            .parse::<u8>()
            .map_err(|_| "--finest-level needs a whole number")?,
        None => FINEST_LEVEL,
    };
    let text =
        std::fs::read_to_string(region_path).map_err(|error| format!("{region_path}: {error}"))?;
    let region = Region::parse(&text).map_err(|error| error.to_string())?;
    let chosen = choose_sources(&region, &cache)?;

    let index = plan(
        &region.bounds,
        finest_level,
        &manifest::attribution(&chosen.records),
    );
    let tiles = tiles_of(&index);
    say(&format!(
        "{}: {} tiles down to level {}",
        region.title,
        tiles.len(),
        index.max_level().unwrap_or(0)
    ));

    let mut downloads: Vec<Download> = chosen
        .elevation_tiles
        .iter()
        .map(|tile| usgs::download(tile, &cache))
        .collect();
    downloads.push(sentinel2::download(&chosen.scene_path, &cache));
    downloads.extend(
        terrarium_tiles_for(&tiles)
            .into_iter()
            .map(|key| terrarium::download(key, &cache)),
    );
    say(&format!("checking {} source files", downloads.len()));
    let fetched = fetch_all(&downloads).map_err(|error| error.to_string())?;
    say(&format!(
        "downloaded {fetched}, {} already cached",
        downloads.len() - fetched
    ));

    // The detailed heights are needed wherever a detailed tile reaches.
    let detailed_area = tiles
        .iter()
        .filter(|tile| tile.level >= FIRST_DETAILED_LEVEL)
        .map(TileId::bounds)
        .reduce(|a, b| ow_geo::GeoRect {
            west_rad: a.west_rad.min(b.west_rad),
            south_rad: a.south_rad.min(b.south_rad),
            east_rad: a.east_rad.max(b.east_rad),
            north_rad: a.north_rad.max(b.north_rad),
        })
        .unwrap_or(region.bounds)
        .expanded(TileId::size_rad(FIRST_DETAILED_LEVEL) * 0.05);
    say("loading detailed heights");
    let elevation = Elevation::load(&chosen.elevation_tiles, &cache, &detailed_area)
        .map_err(|error| error.to_string())?;
    say("loading imagery");
    let scene = Scene::load(&sentinel2::download(&chosen.scene_path, &cache).path)
        .map_err(|error| error.to_string())?;
    let sources = Sources {
        elevation,
        terrarium: Terrarium::new(&cache),
        scene,
    };

    say(&format!("building on {threads} threads"));
    let next = AtomicUsize::new(0);
    let failures: Mutex<Vec<String>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let position = next.fetch_add(1, Ordering::Relaxed);
                    let Some(id) = tiles.get(position) else { break };
                    let result = sources.build(*id).and_then(|tile| {
                        write_file(
                            &tile_path(&out, &index.layer, &index.state, *id),
                            &tile.encode(),
                        )
                    });
                    if let Err(problem) = result
                        && let Ok(mut failures) = failures.lock()
                    {
                        failures.push(problem);
                    }
                    if position % 500 == 499 {
                        say(&format!("  {} of {}", position + 1, tiles.len()));
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap_or_default();
    if !failures.is_empty() {
        return Err(format!(
            "{} tiles failed, first: {}",
            failures.len(),
            failures.first().map_or("", String::as_str)
        ));
    }

    write_file(&index_path(&out, &index), index.to_text().as_bytes())?;
    let json = manifest::to_json(
        &region,
        &chosen.records,
        tiles.len() as u64,
        index.max_level().unwrap_or(0),
    )?;
    write_file(&out.join("manifest.json"), json.as_bytes())?;
    write_file(
        &out.join("ATTRIBUTION.txt"),
        format!("{}\n", manifest::attribution(&chosen.records)).as_bytes(),
    )?;
    check(&out)
}

fn check(out: &Path) -> Result<(), String> {
    let path = out.join("terrain").join("base").join(INDEX_FILE);
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let index = TilesetIndex::parse(&text).map_err(|error| error.to_string())?;
    say("validating");
    let report = validate(out, &index);
    say(&format!(
        "{} tiles, {} shared edges compared, {:.1} MB, {} problems",
        report.tiles,
        report.edges,
        report.bytes as f64 / 1.0e6,
        report.problems.len()
    ));
    if report.problems.is_empty() {
        return Ok(());
    }
    Err(report.problems.join("\n"))
}

fn run(arguments: &[String]) -> Result<(), String> {
    let (command, rest) = arguments.split_first().ok_or(USAGE)?;
    let options = options(rest)?;
    match command.as_str() {
        "build" => build(&options),
        "validate" => check(Path::new(
            options.get("out").map_or(DEFAULT_OUT, String::as_str),
        )),
        _ => Err(USAGE.to_owned()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}");
            ExitCode::FAILURE
        }
    }
}
