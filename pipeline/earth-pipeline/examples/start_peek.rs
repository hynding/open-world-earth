//! Says what stands around a place in the built tiles, to help choose where
//! a player starts: the nearest buildings and the nearest stretches of road
//! with the direction the road runs, and the nearest shops with where to
//! stand to walk in through each one's door.
//! `cargo run --release -p earth-pipeline --example start_peek -- LAT LON`

use ow_built::{BuiltTile, GeoPoint, door_of};
use ow_economy::{ShopKind, shop_name};
use ow_geo::TileId;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

/// The level of the finest built tiles.
const LEVEL: u8 = 15;
/// Metres in one degree of latitude.
const METRES_PER_DEGREE: f64 = 111_320.0;
/// How far outside a shop's door a player is told to start, in metres.
const OUTSIDE_DOOR_M: f64 = 5.0;

/// Metres east and north of `from` to `to`.
fn offset_m(from: GeoPoint, to: GeoPoint) -> (f64, f64) {
    (
        (to.longitude_deg - from.longitude_deg)
            * METRES_PER_DEGREE
            * from.latitude_deg.to_radians().cos(),
        (to.latitude_deg - from.latitude_deg) * METRES_PER_DEGREE,
    )
}

/// The compass bearing of an offset, in degrees.
fn bearing_deg(east_m: f64, north_m: f64) -> f64 {
    east_m.atan2(north_m).to_degrees().rem_euclid(360.0)
}

fn peek(arguments: &[String]) -> Result<String, String> {
    let [latitude, longitude] = arguments else {
        return Err("usage: start_peek LAT LON".to_owned());
    };
    let latitude: f64 = latitude
        .parse()
        .map_err(|error| format!("{latitude}: {error}"))?;
    let longitude: f64 = longitude
        .parse()
        .map_err(|error| format!("{longitude}: {error}"))?;
    let here = GeoPoint::new(longitude, latitude);
    let center = TileId::containing(LEVEL, latitude.to_radians(), longitude.to_radians());
    let mut buildings = Vec::new();
    let mut roads = Vec::new();
    let mut shops = Vec::new();
    for y in center.y.saturating_sub(1)..=center.y + 1 {
        for x in center.x.saturating_sub(1)..=center.x + 1 {
            let path = Path::new("data/tiles/built/base")
                .join(LEVEL.to_string())
                .join(x.to_string())
                .join(format!("{y}.owt"));
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let tile = BuiltTile::decode(&bytes).map_err(|error| error.to_string())?;
            for building in &tile.buildings {
                let nearest = building
                    .footprint
                    .iter()
                    .map(|corner| offset_m(here, *corner))
                    .map(|(east, north)| (east.hypot(north), bearing_deg(east, north)))
                    .fold(
                        (f64::MAX, 0.0),
                        |best, next| if next.0 < best.0 { next } else { best },
                    );
                buildings.push((
                    nearest.0,
                    nearest.1,
                    building.height_m,
                    building.footprint.len(),
                ));
            }
            for place in &tile.places {
                let (Some(kind), Some(door)) =
                    (ShopKind::from_index(place.kind), door_of(&tile, place))
                else {
                    continue;
                };
                let (east, north) = offset_m(here, door.point);
                // A start outside the door, facing in.
                let back = (
                    -door.inward_rad.sin() * OUTSIDE_DOOR_M,
                    -door.inward_rad.cos() * OUTSIDE_DOOR_M,
                );
                let outside = GeoPoint::new(
                    door.point.longitude_deg
                        + back.0 / (METRES_PER_DEGREE * door.point.latitude_deg.to_radians().cos()),
                    door.point.latitude_deg + back.1 / METRES_PER_DEGREE,
                );
                // The road the door opens on: the nearest road point.
                let street = tile
                    .roads
                    .iter()
                    .flat_map(|road| road.points.iter().map(move |point| (road, point)))
                    .map(|(road, point)| {
                        let (east, north) = offset_m(door.point, point.point);
                        (east.hypot(north), road.width_m, format!("{:?}", road.kind))
                    })
                    .fold(None, |best: Option<(f64, f32, String)>, next| match best {
                        Some(best) if best.0 <= next.0 => Some(best),
                        _ => Some(next),
                    });
                shops.push((
                    street.map_or_else(
                        || "no road in its tile".to_owned(),
                        |(distance, width, kind)| {
                            format!("{kind} road {width:.0} m wide, {distance:.0} m off")
                        },
                    ),
                    east.hypot(north),
                    shop_name(kind, u64::from(place.seed)),
                    kind.title(),
                    outside,
                    door.inward_rad.to_degrees().rem_euclid(360.0),
                    door.width_m,
                ));
            }
            for road in &tile.roads {
                for pair in road.points.windows(2) {
                    let (east, north) = offset_m(here, pair[0].point);
                    let (run_east, run_north) = offset_m(pair[0].point, pair[1].point);
                    roads.push((
                        east.hypot(north),
                        pair[0].point,
                        bearing_deg(run_east, run_north),
                        road.width_m,
                        format!("{:?}", road.kind),
                    ));
                }
            }
        }
    }
    buildings.sort_by(|a, b| a.0.total_cmp(&b.0));
    roads.sort_by(|a, b| a.0.total_cmp(&b.0));
    shops.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut text =
        String::from("nearest building corners: metres, bearing, wall height, corners\n");
    for (distance, bearing, height, corners) in buildings.iter().take(8) {
        text.push_str(&format!(
            "  {distance:6.1} m at {bearing:3.0} deg, {height:.0} m high, {corners} corners\n"
        ));
    }
    text.push_str("nearest road points: metres, place, the way the road runs, width, kind\n");
    for (distance, point, runs, width, kind) in roads.iter().take(10) {
        text.push_str(&format!(
            "  {distance:6.1} m  {:.5},{:.5}  runs {runs:3.0} deg, {width:.0} m wide, {kind}\n",
            point.latitude_deg, point.longitude_deg
        ));
    }
    text.push_str(
        "nearest shops: metres, name, kind, a start 5 m outside the door facing in, door width, its road\n",
    );
    for (street, distance, name, kind, outside, heading, width) in shops.iter().take(14) {
        text.push_str(&format!(
            "  {distance:6.1} m  {name} ({kind})  play {:.6},{:.6},{heading:.0}  door {width:.1} m  on a {street}\n",
            outside.latitude_deg, outside.longitude_deg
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
