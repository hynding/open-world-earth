//! The pipeline's command line.
//!
//! ```text
//! earth-pipeline new-region [--title WORDS] [--name NAME] [--at LAT,LON] [--size KM[,KM]]
//!                           [--out FILE]
//! earth-pipeline build --region FILE [--cache DIR] [--out DIR] [--threads N] [--finest-level N]
//!                      [--only terrain|built|atlas]
//! earth-pipeline validate [--out DIR]
//! earth-pipeline compare --region FILE [--cache DIR] [--out DIR] [--around W,S,E,N]
//! earth-pipeline import FILE --out DIR [--around LAT,LON,METRES] [--at LAT,LON[,DEGREES]]
//!                       [--name NAME] [--title WORDS] [--made-of MATERIAL] [--scale N]
//!                       [--detail METRES] [--pictures PIXELS]
//! ```

use earth_codec_image::encode_png;
use earth_pipeline::build::{Sources, terrarium_tiles_for, tile_path};
use earth_pipeline::built::creeks::{self, Creek};
use earth_pipeline::built::grading::{Grading, Ground};
use earth_pipeline::built::harbours::Harbours;
use earth_pipeline::built::rocks::Rocks;
use earth_pipeline::built::waters::{self, Water};
use earth_pipeline::built::yards::Yards;
use earth_pipeline::built::{self, City, Summary};
use earth_pipeline::compare::{self, compare};
use earth_pipeline::fetch::{Download, fetch_all};
use earth_pipeline::import;
use earth_pipeline::limits::{self, Found};
use earth_pipeline::manifest;
use earth_pipeline::new_region::{self, Online, Talk, Wanted};
use earth_pipeline::plan::{FINEST_LEVEL, detailed_area, plan, tiles_of};
use earth_pipeline::region::Region;
use earth_pipeline::seafloor::{SeaFloor, WithFloor};
use earth_pipeline::sources::coned::{self, MeasuredFloor};
use earth_pipeline::sources::copernicus;
use earth_pipeline::sources::geology;
use earth_pipeline::sources::land_cover::{self, LandCover};
use earth_pipeline::sources::lidar;
use earth_pipeline::sources::natural_earth::NaturalEarth;
use earth_pipeline::sources::overture::{Box2, Overture, collections};
use earth_pipeline::sources::sentinel2::{self, Mosaic, Scene};
use earth_pipeline::sources::terrarium::{self, Terrarium};
use earth_pipeline::sources::usgs::{self, Elevation, Heights};
use earth_pipeline::sources::{SourceRecord, heights_download};
use earth_pipeline::survey::Survey;
use earth_pipeline::treetops::treetops;
use earth_pipeline::validate::validate;
use earth_pipeline::world;
use ow_built::BuiltTile;
use ow_geo::{GeoRect, TileId};
use ow_viewer::Atlas;
use ow_world::TilesetIndex;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const USAGE: &str = "usage:
  earth-pipeline new-region [--title WORDS] [--name NAME] [--at LAT,LON] [--size KM[,KM]]
                            [--out FILE]
  new-region begins a region anywhere: it asks for what is not given here, looks
  up which sources cover the place, and writes the region file to build from.
  earth-pipeline build --region FILE [--cache DIR] [--out DIR] [--threads N] [--finest-level N]
                       [--only terrain|built|atlas]
  earth-pipeline validate [--out DIR]
  earth-pipeline compare --region FILE [--cache DIR] [--out DIR] [--around W,S,E,N]
  earth-pipeline pack [--out DIR] --pack FILE.owpk
  earth-pipeline import FILE --out DIR [--around LAT,LON,METRES] [--at LAT,LON[,DEGREES]]
                        [--name NAME] [--title WORDS] [--made-of MATERIAL] [--scale N]
                        [--detail METRES] [--pictures PIXELS]
  import makes a mod of a model or map of another program: glTF, VRM, OpenUSD,
  CityGML, CityJSON, 3D Tiles, PMTiles and LAS. --around takes only a part of
  a map. --at says where to put it, and how far its front is turned from north.";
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
    scene_paths: Vec<String>,
    records: Vec<SourceRecord>,
    sea_floor: Option<coned::Chosen>,
    survey: Option<lidar::Chosen>,
    geology: Option<geology::Chosen>,
    overture: Option<Overture>,
    natural_earth: Option<NaturalEarth>,
    /// Whether the colours of the world's land are wanted.
    has_land_cover: bool,
}

fn choose_sources(region: &Region, cache: &Path) -> Result<Chosen, String> {
    if !["usgs-3dep-13", copernicus::KIND].contains(&region.elevation.kind.as_str()) {
        return Err(format!(
            "elevation source {} is not supported",
            region.elevation.kind
        ));
    }
    if let Some(other) = region
        .imagery
        .iter()
        .find(|imagery| imagery.kind != "sentinel-2-l2a")
    {
        return Err(format!("imagery source {} is not supported", other.kind));
    }
    if region.global_elevation.kind != "terrarium" {
        return Err(format!(
            "global elevation source {} is not supported",
            region.global_elevation.kind
        ));
    }
    let mut scenes = Vec::new();
    for imagery in &region.imagery {
        let [scene_path, date] = &imagery.arguments[..] else {
            return Err("an imagery line needs a scene path and a date".to_owned());
        };
        scenes.push((scene_path.clone(), date.clone()));
    }
    let elevation_tiles = region.elevation.arguments.clone();
    if elevation_tiles.is_empty() {
        return Err("the elevation line names no tiles".to_owned());
    }
    let is_fine = region.elevation.kind != copernicus::KIND;
    if let Some(other) = (elevation_tiles.iter()).find(|tile| copernicus::is_tile(tile) == is_fine)
    {
        return Err(format!("{other} is no tile of {}", region.elevation.kind));
    }
    let record = if is_fine {
        usgs::record
    } else {
        copernicus::record
    };
    let mut records = vec![record(&elevation_tiles, cache)];
    records.extend(
        scenes
            .iter()
            .map(|(scene_path, date)| sentinel2::record(scene_path, date, cache)),
    );
    records.push(terrarium::record());
    let sea_floor = match &region.sea_floor {
        None => None,
        Some(source) if source.kind != coned::KIND => {
            return Err(format!("sea floor source {} is not supported", source.kind));
        }
        Some(source) => {
            let sea_floor = coned::Chosen::parse(&source.arguments)?;
            records.push(sea_floor.record());
            Some(sea_floor)
        }
    };
    let survey = match &region.survey {
        None => None,
        Some(source) if source.kind != "usgs-lidar" => {
            return Err(format!("survey source {} is not supported", source.kind));
        }
        Some(source) => {
            let survey = lidar::Chosen::parse(&source.arguments)?;
            records.push(survey.record());
            Some(survey)
        }
    };
    let geology = match &region.geology {
        None => None,
        Some(source) if source.kind != geology::KIND => {
            return Err(format!("geology source {} is not supported", source.kind));
        }
        Some(source) => {
            let geology = geology::Chosen::parse(&source.arguments)?;
            records.push(geology.record());
            Some(geology)
        }
    };
    let overture = match &region.built {
        None => None,
        Some(built) => {
            let [release] = &built.arguments[..] else {
                return Err("the built line needs one release name".to_owned());
            };
            if built.kind != "overture" {
                return Err(format!("built source {} is not supported", built.kind));
            }
            let overture = Overture::new(release, cache);
            records.push(overture.record());
            Some(overture)
        }
    };
    let natural_earth = match &region.world {
        None => None,
        Some(source) => {
            let [release] = &source.arguments[..] else {
                return Err("the world line needs one release name".to_owned());
            };
            if source.kind != "natural-earth" {
                return Err(format!("world source {} is not supported", source.kind));
            }
            let natural_earth = NaturalEarth::new(release, cache);
            records.push(natural_earth.record());
            Some(natural_earth)
        }
    };
    let has_land_cover = match &region.land_cover {
        None => false,
        Some(source) if source.kind != "natural-earth" => {
            return Err(format!(
                "land cover source {} is not supported",
                source.kind
            ));
        }
        Some(_) if natural_earth.is_none() => {
            return Err("the land-cover line needs a world line, for the lakes".to_owned());
        }
        Some(_) => {
            records.push(land_cover::record());
            true
        }
    };
    let problems = manifest::problems(region, &records);
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(Chosen {
        elevation_tiles,
        scene_paths: scenes
            .into_iter()
            .map(|(scene_path, _)| scene_path)
            .collect(),
        records,
        sea_floor,
        survey,
        geology,
        overture,
        natural_earth,
        has_land_cover,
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

    let only = options.get("only").map(String::as_str);
    if !matches!(only, None | Some("terrain" | "built" | "atlas")) {
        return Err("--only needs terrain, built or atlas".to_owned());
    }
    if only == Some("atlas") {
        // It is made from the layers that are there, in a few seconds.
        write_atlas(&region, chosen.natural_earth.as_ref(), &out)?;
        return check_atlas(&out);
    }

    let mut downloads: Vec<Download> = chosen
        .elevation_tiles
        .iter()
        .map(|tile| heights_download(tile, &cache))
        .collect();
    downloads.extend(
        chosen
            .scene_paths
            .iter()
            .map(|scene_path| sentinel2::download(scene_path, &cache)),
    );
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
    let detailed_area = detailed_area(&tiles, &region.bounds);
    let (grading, waters, creeks, tunnels, rocks, yards) = match &chosen.overture {
        Some(overture) => {
            say("grading the ground for the roads");
            let elevation = Elevation::load(&chosen.elevation_tiles, &cache, &detailed_area)
                .map_err(|error| error.to_string())?;
            let grading = city_of_roads(
                &region,
                overture,
                &Ground::new(&elevation, &Grading::default()),
                false,
                |city| city.grading(),
            )?;
            say("filling pools, ponds and creeks");
            let (waters, creeks) =
                find_waters(&region, overture, &Ground::new(&elevation, &grading))?;
            // The ends of a tunnel are looked for in the ground as it is after grading,
            // as they are when its road is built.
            say("digging tunnels");
            let tunnels = city_of_roads(
                &region,
                overture,
                &Ground::new(&elevation, &grading),
                true,
                |city| city.tunnels().to_vec(),
            )?;
            say("looking for caves and crags");
            let rocks = find_rocks(&region, overture, &Ground::new(&elevation, &grading))?;
            let yards = if only == Some("built") {
                Yards::default()
            } else {
                say("laying out yards");
                find_yards(&region, overture)?
            };
            (grading, waters, creeks, tunnels, rocks, yards)
        }
        None => (
            Grading::default(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Rocks::default(),
            Yards::default(),
        ),
    };
    say(&format!(
        "{} heights graded, {} pools and ponds, {:.1} km of creeks",
        grading.len(),
        waters.len(),
        creeks.iter().map(Creek::length_m).sum::<f64>() / 1000.0
    ));
    for tunnel in &tunnels {
        let (long_m, covered_m) = tunnel.length_m();
        let (longitude, latitude) = tunnel.begins();
        say(&format!(
            "a tunnel from {latitude:.5}, {longitude:.5}, {long_m:.0} m long, \
             {covered_m:.0} m of it with a ceiling"
        ));
    }
    let (caves, crags) = rocks.count();
    say(&format!("{caves} caves and {crags} crags"));
    for rock in rocks.list() {
        say(&rock);
    }
    // The city is built and let go before the ground's own sources are
    // loaded, because a large region's would not fit in memory together.
    let harbours = harbours_of(&region, &chosen)?;
    say("measuring the sea");
    let sea_floor = measure_sea(&chosen, harbours.clone(), &cache, &detailed_area)?;
    let mut found = Vec::new();
    let built_summary = match (&chosen.overture, only) {
        (Some(overture), None | Some("built")) => {
            say("loading heights and imagery for the city");
            let elevation = Elevation::load(&chosen.elevation_tiles, &cache, &detailed_area)
                .map_err(|error| error.to_string())?;
            let ground = Ground::new(&elevation, &grading);
            let scene = load_scenes(&chosen.scene_paths, &cache, |path| {
                Scene::load_part(path, &region.bounds)
            })?;
            let survey = load_survey(&region, chosen.survey.as_ref(), &cache)?;
            let mut city = City::new(region.bounds, &ground, &scene);
            if let Some(survey) = &survey {
                say("looking for trees in the survey");
                let trees = treetops(survey, &ground, &|_| true)?;
                say(&format!("{} trees measured", trees.len()));
                let date = chosen.survey.as_ref().map_or("", |it| it.date.as_str());
                city.measured_by((survey, date), trees, region.most_trees);
                city.slender_trees_are(region.slender_trees);
            }
            city.build_in(&region.styles);
            city.run_on(&region.rails);
            city.call_out_from(&region.fire_stations);
            city.name_in_public(&region.public_names);
            city.step_down_from_piers(&region.pier_steps);
            city.plant_with(&region.trees);
            city.lies_on_graded_ground();
            city.keep_clear_of(&waters);
            let summary = build_city(
                &region,
                overture,
                (city, &harbours),
                &overture.record().attribution,
                &out,
            )?;
            found = limits::guessed(&summary, sea_floor.modelled_share());
            if let Some(survey) = &survey {
                say("comparing the town with what was measured");
                let bed = WithFloor {
                    land: &elevation,
                    sea: &sea_floor,
                };
                let (compared, _) =
                    compare(&finest_tiles(&out)?, survey, (&elevation, &bed), &scene)?;
                compared.lines().iter().for_each(|line| say(line));
                found.extend(limits::out(&compared));
            }
            Some(summary)
        }
        _ => None,
    };
    // The names of what was built are in the atlas too.
    write_atlas(&region, chosen.natural_earth.as_ref(), &out)?;
    if only == Some("built") {
        return write_manifest(
            &out,
            &region,
            &chosen.records,
            &index,
            tiles.len(),
            (built_summary, &found),
        );
    }

    say("loading detailed heights");
    let elevation = Elevation::load(&chosen.elevation_tiles, &cache, &detailed_area)
        .map_err(|error| error.to_string())?;
    say("loading imagery");
    let scene = load_scenes(&chosen.scene_paths, &cache, Scene::load)?;
    let land_cover = match &chosen.natural_earth {
        Some(natural_earth) if chosen.has_land_cover => {
            say("colouring the land of the world");
            fetch_all(&natural_earth.downloads()).map_err(|error| error.to_string())?;
            fetch_all(&[land_cover::download(&cache)]).map_err(|error| error.to_string())?;
            Some(LandCover::load(natural_earth, &cache)?)
        }
        _ => None,
    };
    let geology = match &chosen.geology {
        Some(map) => {
            say("reading what lies below the surface");
            fetch_all(&[map.download(&cache)]).map_err(|error| error.to_string())?;
            let map = map.load(&cache, &region.bounds)?;
            let mapped = map.mapped_share() * 100.0;
            say(&format!("  {mapped:.0} in 100 of the region were mapped"));
            Some(map)
        }
        None => None,
    };
    let sources = Sources {
        elevation,
        land_cover,
        terrarium: Terrarium::new(&cache),
        scene,
        sea_floor,
        grading,
        waters,
        tunnels,
        rocks,
        creeks,
        yards,
        geology,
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
    write_manifest(
        &out,
        &region,
        &chosen.records,
        &index,
        tiles.len(),
        (built_summary, &found),
    )
}

fn write_manifest(
    out: &Path,
    region: &Region,
    records: &[SourceRecord],
    index: &TilesetIndex,
    tile_count: usize,
    (built, found): (Option<Summary>, &[Found]),
) -> Result<(), String> {
    let json = manifest::to_json(
        region,
        records,
        tile_count as u64,
        index.max_level().unwrap_or(0),
        built.as_ref(),
        found,
    )?;
    write_file(&out.join("manifest.json"), json.as_bytes())?;
    write_file(
        &out.join("ATTRIBUTION.txt"),
        format!("{}\n", manifest::attribution(records)).as_bytes(),
    )?;
    check(out)?;
    // What was built stays, so that it can be looked at.
    if built.is_some() {
        within_limits(region, found)?;
    }
    Ok(())
}

/// Fails if more is guessed or out than the region allows.
fn within_limits(region: &Region, found: &[Found]) -> Result<(), String> {
    let broken = limits::broken(&region.limits, found);
    if broken.is_empty() {
        return Ok(());
    }
    Err(format!(
        "too much is guessed, or is not as the real place is:\n  {}",
        broken.join("\n  ")
    ))
}

/// The water of the region's harbours.
fn harbours_of(region: &Region, chosen: &Chosen) -> Result<Harbours, String> {
    let Some(overture) = &chosen.overture else {
        return Ok(Harbours::default());
    };
    let columns = ["geometry", "source_tags"];
    let rows = overture.rows(collections::WATER, &area_of(region), &columns)?;
    Ok(Harbours::of(&rows))
}

/// Finds the sea inside `area`, and its floor.
fn measure_sea(
    chosen: &Chosen,
    harbours: Harbours,
    cache: &Path,
    area: &GeoRect,
) -> Result<SeaFloor, String> {
    let elevation =
        Elevation::load(&chosen.elevation_tiles, cache, area).map_err(|error| error.to_string())?;
    let load = |it: &coned::Chosen| it.load(area, cache);
    let measured: Option<MeasuredFloor> = chosen.sea_floor.as_ref().map(load).transpose()?;
    let floor = SeaFloor::new(area, harbours, measured, |latitude, longitude| {
        elevation.sample(latitude, longitude)
    });
    say(&format!(
        "the floor under {:.1} in 100 of the sea is modelled",
        floor.modelled_share() * 100.0
    ));
    Ok(floor)
}

/// Loads the region's survey, if it has one. The first time it takes some minutes.
fn load_survey(
    region: &Region,
    chosen: Option<&lidar::Chosen>,
    cache: &Path,
) -> Result<Option<Survey>, String> {
    let Some(chosen) = chosen else {
        return Ok(None);
    };
    say("loading what was measured of buildings and trees");
    chosen.load(&region.bounds, cache).map(Some)
}

/// Loads each imagery scene with `load` and lays them side by side.
fn load_scenes<E: std::fmt::Display>(
    scene_paths: &[String],
    cache: &Path,
    load: impl Fn(&Path) -> Result<Scene, E>,
) -> Result<Mosaic, String> {
    let scenes: Result<Vec<Scene>, String> = scene_paths
        .iter()
        .map(|scene_path| {
            load(&sentinel2::download(scene_path, cache).path)
                .map_err(|error| format!("{scene_path}: {error}"))
        })
        .collect();
    Ok(Mosaic::new(scenes?))
}

/// What is read of each stretch of road.
const SEGMENT_COLUMNS: &[&str] = &[
    "geometry",
    "subtype",
    "class",
    "subclass",
    "names",
    "road_flags",
    "level_rules",
    "access_restrictions",
];
/// What is read of each pier, wall, pole and other thing people have built.
const INFRASTRUCTURE_COLUMNS: &[&str] = &["geometry", "class", "names", "source_tags"];

fn area_of(region: &Region) -> Box2 {
    Box2 {
        west: region.bounds.west_rad.to_degrees(),
        south: region.bounds.south_rad.to_degrees(),
        east: region.bounds.east_rad.to_degrees(),
        north: region.bounds.north_rad.to_degrees(),
    }
}

/// Reads the region's roads as they lie on `ground`, graded for them already or not, and
/// gives what `take` makes of them.
fn city_of_roads<T>(
    region: &Region,
    overture: &Overture,
    ground: &Ground<'_>,
    is_graded: bool,
    take: impl FnOnce(&City<'_>) -> T,
) -> Result<T, String> {
    let area = area_of(region);
    let no_pictures = Mosaic::new(Vec::new());
    let mut city = City::new(region.bounds, ground, &no_pictures);
    city.run_on(&region.rails);
    city.step_down_from_piers(&region.pier_steps);
    if is_graded {
        city.lies_on_graded_ground();
    }
    // Piers come first, because roads on them leave the ground alone.
    let rows = overture.rows(collections::INFRASTRUCTURE, &area, INFRASTRUCTURE_COLUMNS)?;
    city.add_infrastructure(&rows);
    city.add_segments(&overture.rows(collections::SEGMENTS, &area, SEGMENT_COLUMNS)?);
    Ok(take(&city))
}

/// Reads the region's pools, ponds and creeks and lays them in the ground, but for what
/// is under a building or a road.
fn find_waters(
    region: &Region,
    overture: &Overture,
    ground: &Ground<'_>,
) -> Result<(Vec<Water>, Vec<Creek>), String> {
    let area = area_of(region);
    let rows = overture.rows(
        collections::WATER,
        &area,
        &["geometry", "subtype", "class", "names", "source_tags"],
    )?;
    let mut found = waters::waters(&rows, &region.bounds);
    let mut running = creeks::creeks(&rows, &region.bounds, &|at| {
        ground.sample(at.1, at.0).map(f64::from)
    });
    creeks::lead_under(
        &mut running,
        &overture.rows(collections::SEGMENTS, &area, SEGMENT_COLUMNS)?,
    );
    for part in collections::BUILDINGS {
        overture.each_group(part, &area, &["geometry"], &mut |rows| {
            waters::keep_open(&mut found, &rows);
            creeks::keep_out(&mut running, &rows);
        })?;
    }
    let laid = waters::lay(found, &|latitude, longitude| {
        ground.sample(latitude, longitude)
    });
    creeks::end_at(&mut running, &laid);
    Ok((laid, running))
}

/// Finds places for the region's caves and crags, clear of its buildings and roads.
fn find_rocks(region: &Region, overture: &Overture, ground: &Ground<'_>) -> Result<Rocks, String> {
    if region.rocks.is_empty() {
        return Ok(Rocks::default());
    }
    let mut buildings = Vec::new();
    for part in collections::BUILDINGS {
        overture.each_group(part, &area_of(region), &["geometry"], &mut |rows| {
            buildings.extend(rows);
        })?;
    }
    city_of_roads(region, overture, ground, true, |city| {
        city.rocks(&region.rocks, ground, &buildings)
    })
}

/// Reads the region's buildings and gives each the ground round it, and finds the beaches.
fn find_yards(region: &Region, overture: &Overture) -> Result<Yards, String> {
    let mut yards = Yards::default();
    let area = area_of(region);
    for part in collections::BUILDINGS {
        overture.each_group(part, &area, &["geometry"], &mut |rows| yards.add(&rows))?;
    }
    yards.add_piers(&overture.rows(collections::INFRASTRUCTURE, &area, INFRASTRUCTURE_COLUMNS)?);
    yards.add_beaches(&overture.rows(collections::LAND, &area, &["geometry", "class"])?);
    say(&format!(
        "{} buildings have a yard, and {} beaches are sand",
        yards.len(),
        yards.beaches()
    ));
    Ok(yards)
}

/// Reads the region's buildings, roads and names and writes the built layer.
fn build_city(
    region: &Region,
    overture: &Overture,
    (mut city, harbours): (City<'_>, &Harbours),
    attribution: &str,
    out: &Path,
) -> Result<Summary, String> {
    let area = area_of(region);
    say("reading piers");
    let rows = overture.rows(collections::INFRASTRUCTURE, &area, INFRASTRUCTURE_COLUMNS)?;
    city.add_infrastructure(&rows);
    city.add_docks(&rows, harbours);
    city.add_standing(&rows);
    city.find_helipads(&rows);
    say("reading buildings");
    for part in collections::BUILDINGS {
        overture.each_group(
            part,
            &area,
            &[
                "geometry",
                "height",
                "num_floors",
                "class",
                "subtype",
                "roof_shape",
                "roof_height",
                "facade_color",
                "roof_color",
                "names",
                "is_underground",
                "sources",
            ],
            &mut |rows| city.add_buildings(&rows),
        )?;
    }
    // Roads are read whole: a road's name goes on its longest stretch, which
    // can only be chosen with every stretch in hand.
    let segments = overture.rows(collections::SEGMENTS, &area, SEGMENT_COLUMNS)?;
    city.add_forgotten(&segments)?;
    city.add_helipads();
    city.add_car_parks(&rows);
    say("reading sports grounds");
    let land_use = overture.rows(
        collections::LAND_USE,
        &area,
        &["geometry", "class", "names", "source_tags"],
    )?;
    city.add_grounds(&land_use);
    say("reading roads");
    city.add_segments(&segments);
    drop(segments);
    city.open_courts();
    city.add_platforms();
    city.add_crossing_gates();
    city.add_picnic_tables(&land_use);
    // They keep clear of the buildings and the roads.
    city.add_barriers(&rows);
    say("reading names");
    city.add_divisions(&overture.rows(
        collections::DIVISIONS,
        &area,
        &["geometry", "subtype", "class", "names", "population"],
    )?);
    let land = overture.rows(collections::LAND, &area, &["geometry", "class", "names"])?;
    city.add_land(&land);
    say("reading places");
    let places = overture.rows(collections::PLACES, &area, &["geometry", "categories"])?;
    city.add_places(&places);
    city.clear_aprons();
    city.pave_aprons();
    city.add_flagpoles(&places);
    say("putting things on the beaches and the quays");
    city.add_beach_things(&land);
    city.add_quay_things(harbours);
    say("putting things round sports grounds, car parks and gas stations and by the roads");
    city.add_scenes(&land_use);
    city.add_campus_things(&land_use);
    city.add_ground_things();
    city.add_freeway_things();
    city.add_road_signs(&land_use);
    say("putting signs before places and things in the hills");
    city.add_place_signs(&places);
    city.add_hill_things();
    say("planting trees");
    city.plant_trees();
    city.finish();

    let index = city.index(attribution);
    // Remove what an earlier build left, so no stale tile outlives it.
    let folder = out.join(&index.layer).join(&index.state);
    if folder.exists() {
        std::fs::remove_dir_all(&folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    for level in built::COARSEST_LEVEL..=built::FINEST_LEVEL {
        let mut count = 0;
        let mut bytes = 0;
        // A level is built and written a band of rows at a time, because
        // the tiles of a large region would not fit in memory together.
        for rows in city.bands(level) {
            for tile in city.tiles(level, &rows) {
                let encoded = tile.encode();
                count += 1;
                bytes += encoded.len() as u64;
                write_file(
                    &tile_path(out, &index.layer, &index.state, tile.id),
                    &encoded,
                )?;
            }
        }
        say(&format!(
            "  level {level}: {count} tiles, {:.1} MB",
            bytes as f64 / 1.0e6
        ));
        city.wrote(count, bytes);
    }
    write_file(&index_path(out, &index), index.to_text().as_bytes())?;
    let summary = city.summary();
    say(&format!(
        "built layer: {} of {} buildings ({} with a height in the source, {} measured, {} added and {} left out as measured), {} of {} roads, {} trees ({} measured), {} pieces of median, {} roundabouts, \
         {} names, {} piers, {} tram stops, {} train stops, {} gates at level crossings, {} platforms, {} things along the streets, {} of them on beaches, quays and by sports grounds and {} signs by the roads, {} pieces of wall, fence and hedge ({} between gardens), \
         {} poles, {} wires, {} car parks, {} sports grounds and the like, {} docks with {} boats, {} of {} places that sell something given a door, {} buildings opened to walk into",
        summary.buildings,
        summary.buildings_in_source,
        summary.buildings_with_height,
        summary.buildings_measured,
        summary.buildings_added,
        summary.buildings_absent,
        summary.roads,
        summary.roads_in_source,
        summary.trees,
        summary.trees_measured,
        summary.medians,
        summary.roundabouts,
        summary.labels,
        summary.piers,
        summary.tram_stops,
        summary.train_stops,
        summary.crossing_gates,
        summary.platforms,
        summary.standing,
        summary.set_out,
        summary.road_signs,
        summary.barriers,
        summary.garden_fences,
        summary.poles,
        summary.wires,
        summary.car_parks,
        summary.grounds,
        summary.docks,
        summary.boats,
        summary.places,
        summary.places_in_source,
        summary.halls
    ));
    say(&format!(
        "{} courtyards open to the sky and {} that fit no building, {} ways into them, {} of these our own guess",
        summary.courts, summary.courts_left_out, summary.ways_into_courts, summary.passages_guessed
    ));
    Ok(summary)
}

/// Writes the names and borders of the world with the names of the built layer.
fn write_atlas(region: &Region, source: Option<&NaturalEarth>, out: &Path) -> Result<(), String> {
    let Some(source) = source else {
        return Ok(());
    };
    say("gathering the names and borders of the world");
    fetch_all(&source.downloads()).map_err(|error| error.to_string())?;
    let atlas = world::atlas(source, region, out)?;
    let index = world::index(&source.record().attribution);
    write_file(
        &tile_path(out, &index.layer, &index.state, world::TILE),
        &atlas.encode(),
    )?;
    write_file(&index_path(out, &index), index.to_text().as_bytes())
}

/// Reads the atlas back, where there is one.
fn check_atlas(out: &Path) -> Result<(), String> {
    let path = tile_path(out, world::LAYER, "base", world::TILE);
    let Ok(bytes) = std::fs::read(&path) else {
        return Ok(());
    };
    let atlas = Atlas::decode(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    let local = atlas.places.iter().filter(|p| p.kind.is_local()).count();
    say(&format!(
        "atlas: {} names of the world, {local} of what is built, {} borders, {:.1} MB",
        atlas.places.len() - local,
        atlas.borders.len(),
        bytes.len() as f64 / 1.0e6
    ));
    if atlas.places.len() == local || atlas.borders.is_empty() {
        return Err("the atlas holds no names or no borders of the world".to_owned());
    }
    Ok(())
}

/// Every tile of an index, from the coarsest it lists down.
fn listed_in(index: &TilesetIndex) -> Vec<TileId> {
    let mut listed = index.roots();
    let mut next = 0;
    while let Some(id) = listed.get(next).copied() {
        next += 1;
        if let Some(children) = id.children() {
            listed.extend(children.into_iter().filter(|child| index.contains(*child)));
        }
    }
    listed
}

/// Reads every tile of the built layer back and counts what the finest
/// level holds.
fn check_built(out: &Path) -> Result<(), String> {
    let path = out.join("built").join("base").join(INDEX_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(());
    };
    let index = TilesetIndex::parse(&text).map_err(|error| error.to_string())?;
    let finest = index.max_level().unwrap_or(0);
    let (mut tiles, mut buildings, mut roads, mut trees, mut labels) = (0, 0, 0, 0, 0);
    let (mut raised, mut steps) = (0, 0);
    let mut problems = Vec::new();
    for id in listed_in(&index) {
        let path = tile_path(out, &index.layer, &index.state, id);
        let tile = std::fs::read(&path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| BuiltTile::decode(&bytes).map_err(|error| error.to_string()));
        match tile {
            Ok(tile) if tile.id != id => {
                problems.push(format!("{}: holds another tile", path.display()));
            }
            Ok(tile) => {
                tiles += 1;
                if id.level == finest {
                    buildings += tile.buildings.len();
                    roads += tile.roads.len();
                    trees += tile.trees.len();
                    labels += tile.labels.len();
                    raised += (tile.buildings.iter().filter(|it| it.stilts.is_some())).count();
                    steps += tile.roads.iter().filter(|it| it.steps).count();
                }
                if let Some(children) = id.children() {
                    let present = children.iter().filter(|c| index.contains(**c)).count();
                    if present != 0 && present != 4 {
                        problems.push(format!("{id:?} has {present} of its four children"));
                    }
                }
            }
            Err(problem) => problems.push(format!("{}: {problem}", path.display())),
        }
    }
    say(&format!(
        "built layer: {tiles} tiles read back; the finest level holds {buildings} buildings, \
         {raised} of them on stilts, {roads} road pieces, {steps} of them steps, {trees} trees and {labels} names; {} problems",
        problems.len()
    ));
    if buildings == 0 || roads == 0 {
        problems.push("the built layer holds no buildings or no roads".to_owned());
    }
    if problems.is_empty() {
        Ok(())
    } else {
        problems.truncate(20);
        Err(problems.join("\n"))
    }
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
    if !report.problems.is_empty() {
        return Err(report.problems.join("\n"));
    }
    check_built(out)?;
    check_atlas(out)
}

/// Begins a region: asks for what the options do not say, looks up its sources, and writes its
/// file.
fn begin_region(options: &HashMap<String, String>) -> Result<(), String> {
    let known = ["title", "name", "at", "size", "out"];
    if let Some(other) = options.keys().find(|name| !known.contains(&name.as_str())) {
        return Err(format!("new-region has no option --{other}"));
    }
    let wanted = Wanted::ask(
        options,
        &mut Talk {
            answers: &mut std::io::stdin().lock(),
            questions: &mut std::io::stdout(),
        },
    )?;
    let file = wanted.file.display();
    if wanted.file.exists() {
        return Err(format!("{file} is there already"));
    }
    say("looking up ground heights and a year of pictures");
    let made = new_region::look_up(&wanted, &Online)?;
    write_file(&wanted.file, made.text.as_bytes())?;
    let (latitude, longitude) = wanted.at;
    let name = &wanted.name;
    say(&format!(
        "{file} is written: {} tiles of ground, from {:.0} MB of heights and pictures, which are \
         kept for the next time, and the map, which is read as it is needed.",
        made.tiles,
        made.bytes as f64 / 1e6
    ));
    if made.heights == copernicus::KIND {
        say("The heights there are 30 m apart and of the surface, so the ground is rougher.");
    }
    say(&format!(
        "Read it over, and then build and play:\n  \
         earth-pipeline build --region {file} --out data/{name}\n  \
         earth-client --tiles data/{name} --play {latitude},{longitude}"
    ));
    Ok(())
}

/// Every tile of the built layer's finest level.
fn finest_tiles(out: &Path) -> Result<Vec<BuiltTile>, String> {
    let path = out.join("built").join("base").join(INDEX_FILE);
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let index = TilesetIndex::parse(&text).map_err(|error| error.to_string())?;
    let finest = index.max_level().unwrap_or(0);
    let ids = listed_in(&index)
        .into_iter()
        .filter(|id| id.level == finest);
    ids.map(|id| {
        let path = tile_path(out, &index.layer, &index.state, id);
        let bytes = std::fs::read(&path).map_err(|error| error.to_string());
        let tile = bytes.and_then(|it| BuiltTile::decode(&it).map_err(|error| error.to_string()));
        tile.map_err(|error| format!("{}: {error}", path.display()))
    })
    .collect()
}

/// Compares what is in the tiles with the region's survey and picture.
fn compare_tiles(options: &HashMap<String, String>) -> Result<(), String> {
    let path = options.get("region").ok_or("compare needs --region")?;
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let mut region = Region::parse(&text).map_err(|error| error.to_string())?;
    let cache = PathBuf::from(options.get("cache").map_or(DEFAULT_CACHE, String::as_str));
    let out = PathBuf::from(options.get("out").map_or(DEFAULT_OUT, String::as_str));
    let chosen = choose_sources(&region, &cache)?;
    let survey = load_survey(&region, chosen.survey.as_ref(), &cache)?;
    let survey = survey.ok_or("the region file names no survey")?;
    let elevation = Elevation::load(&chosen.elevation_tiles, &cache, &region.bounds)
        .map_err(|error| error.to_string())?;
    let harbours = harbours_of(&region, &chosen)?;
    let sea_floor = measure_sea(&chosen, harbours, &cache, &region.bounds)?;
    let bed = WithFloor {
        land: &elevation,
        sea: &sea_floor,
    };
    let scene = load_scenes(&chosen.scene_paths, &cache, |path| {
        Scene::load_part(path, &region.bounds)
    })?;
    let tiles = finest_tiles(&out)?;
    let (comparison, findings) = compare(&tiles, &survey, (&elevation, &bed), &scene)?;
    comparison.lines().iter().for_each(|line| say(line));
    if let Some(area) = options.get("around") {
        let [west, south, east, north] = numbers(area, "around", 4)?[..] else {
            return Err("--around takes west, south, east and north".to_owned());
        };
        let picture = compare::picture(
            &tiles,
            &survey,
            &elevation,
            &findings,
            [west, south, east, north],
        );
        let bytes = encode_png(&picture).map_err(|error| error.to_string())?;
        write_file(&out.join("compared.png"), &bytes)?;
        say(&format!("drawn in {}", out.join("compared.png").display()));
    }
    let mut list = String::new();
    for ((longitude, latitude), off_m) in &findings.tops {
        list.push_str(&format!("top {latitude:.6} {longitude:.6} {off_m:.1}\n"));
    }
    for (longitude, latitude) in &findings.absent {
        list.push_str(&format!("absent {latitude:.6} {longitude:.6}\n"));
    }
    for ((longitude, latitude), area_m2) in &findings.forgotten {
        list.push_str(&format!(
            "forgotten {latitude:.6} {longitude:.6} {area_m2:.0}\n"
        ));
    }
    write_file(&out.join("compared.txt"), list.as_bytes())?;
    // How much was guessed is known only while it is built.
    let found = limits::out(&comparison);
    let limits = region.limits.iter();
    let limits = limits.filter(|limit| found.iter().any(|(name, _)| *name == limit.of));
    region.limits = limits.cloned().collect();
    within_limits(&region, &found)
}

fn run(arguments: &[String]) -> Result<(), String> {
    let (command, rest) = arguments.split_first().ok_or(USAGE)?;
    if command == "import" {
        let (file, rest) = rest.split_first().ok_or(USAGE)?;
        return import_file(file, &options(rest)?);
    }
    let options = options(rest)?;
    match command.as_str() {
        "new-region" => begin_region(&options),
        "build" => build(&options),
        "validate" => check(Path::new(
            options.get("out").map_or(DEFAULT_OUT, String::as_str),
        )),
        "compare" => compare_tiles(&options),
        "pack" => pack_tiles(
            Path::new(options.get("out").map_or(DEFAULT_OUT, String::as_str)),
            Path::new(options.get("pack").ok_or(USAGE)?),
        ),
        _ => Err(USAGE.to_owned()),
    }
}

/// The numbers of an option, with commas between them.
fn numbers(words: &str, name: &str, most: usize) -> Result<Vec<f64>, String> {
    let numbers = words.split(',').map(|it| it.trim().parse::<f64>());
    let numbers: Option<Vec<f64>> = numbers
        .map(|it| it.ok().filter(|it| it.is_finite()))
        .collect();
    let numbers = numbers.filter(|it| it.len() <= most);
    numbers.ok_or_else(|| format!("--{name} takes up to {most} numbers with commas between them"))
}

/// Makes a mod of a file of another program.
fn import_file(file: &str, options: &HashMap<String, String>) -> Result<(), String> {
    let known = [
        "out", "around", "at", "name", "title", "made-of", "scale", "detail", "pictures",
    ];
    if let Some(other) = options.keys().find(|it| !known.contains(&it.as_str())) {
        return Err(format!("there is no --{other} here\n{USAGE}"));
    }
    let one = |name: &str| -> Result<Option<f64>, String> {
        let Some(words) = options.get(name) else {
            return Ok(None);
        };
        Ok(numbers(words, name, 1)?.first().copied())
    };
    let words = |name: &str| options.get(name).cloned().unwrap_or_default();
    let mut wish = import::Wish {
        name: words("name"),
        title: words("title"),
        made_of: words("made-of"),
        ..import::Wish::default()
    };
    if let Some(around) = options.get("around") {
        let [latitude_deg, longitude_deg, within_m] = numbers(around, "around", 3)?[..] else {
            return Err("--around takes a latitude, a longitude and metres".to_owned());
        };
        wish.around = Some([latitude_deg, longitude_deg, within_m]);
    }
    if let Some(at) = options.get("at") {
        (wish.at, wish.facing_deg) = match numbers(at, "at", 3)?[..] {
            [latitude_deg, longitude_deg] => (Some([latitude_deg, longitude_deg]), 0.0),
            [latitude_deg, longitude_deg, facing] => (Some([latitude_deg, longitude_deg]), facing),
            _ => return Err("--at takes a latitude and a longitude".to_owned()),
        };
    }
    wish.scale = one("scale")?.unwrap_or(wish.scale);
    wish.detail_m = one("detail")?.unwrap_or(wish.detail_m);
    wish.picture_size = one("pictures")?.map_or(wish.picture_size, |it| it as u32);
    let out = options
        .get("out")
        .ok_or("import needs --out, a folder for the mod")?;
    let made = import::import(Path::new(file), &wish)?;
    let folder = Path::new(out);
    let text = folder.join(format!("{}.mod", made.name));
    // What somebody has written is not written over.
    let names = made.files.iter().map(|(name, _)| folder.join(name));
    if let Some(there) = names.chain([text.clone()]).find(|it| it.exists()) {
        return Err(format!("{} is there already", there.display()));
    }
    for (name, bytes) in &made.files {
        write_file(&folder.join(name), bytes)?;
    }
    write_file(&text, made.text.as_bytes())?;
    for note in &made.notes {
        say(note);
    }
    say(&format!(
        "made {}: play it with earth-client --mod {}",
        text.display(),
        text.display()
    ));
    Ok(())
}

/// Every file under `folder`, as its path from `folder` with forward
/// slashes and its length in bytes.
fn files_under(folder: &Path, prefix: &str, found: &mut Vec<(String, u64)>) -> Result<(), String> {
    let problem = |error: std::io::Error| format!("{}: {error}", folder.display());
    for entry in std::fs::read_dir(folder).map_err(problem)? {
        let entry = entry.map_err(problem)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let kind = entry.metadata().map_err(problem)?;
        if kind.is_dir() {
            files_under(&entry.path(), &path, found)?;
        } else {
            found.push((path, kind.len()));
        }
    }
    Ok(())
}

/// Writes the tileset in `out` as one pack file, which a client or a
/// server reads in place of the folder.
fn pack_tiles(out: &Path, pack: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    files_under(out, "", &mut files)?;
    if files.is_empty() {
        return Err(format!("{}: no files to pack", out.display()));
    }
    let start = earth_geodata_pack::pack_start(&files)?;
    let problem = |error: std::io::Error| format!("{}: {error}", pack.display());
    let mut writer = std::io::BufWriter::new(std::fs::File::create(pack).map_err(problem)?);
    std::io::Write::write_all(&mut writer, &start).map_err(problem)?;
    let mut bytes = start.len() as u64;
    for (path, length) in earth_geodata_pack::pack_order(&files) {
        let from = out.join(path);
        let mut reader =
            std::fs::File::open(&from).map_err(|error| format!("{}: {error}", from.display()))?;
        let copied = std::io::copy(&mut reader, &mut writer).map_err(problem)?;
        if copied != *length {
            return Err(format!(
                "{}: changed size while it was being packed",
                from.display()
            ));
        }
        bytes += copied;
    }
    std::io::Write::flush(&mut writer).map_err(problem)?;
    say(&format!(
        "packed {} files into {}: {:.1} MB",
        files.len(),
        pack.display(),
        bytes as f64 / 1.0e6
    ));
    Ok(())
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
