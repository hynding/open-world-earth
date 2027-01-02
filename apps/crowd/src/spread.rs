//! A world in which a group of players was last seen all over the map.

use earth_composition::transit::bus_lines;
use earth_composition::{ModeratorList, StoragePort};
use earth_platform_native::FileStorage;
use ow_geo::{Geodetic, LocalFrame};
use ow_math::DVec3;
use ow_runtime::REQUESTED_SAVE;
use ow_session::{CarFit, KeptPlayer, SaveGame, SavedCar};

/// The moment it is in that world: a December noon in California, in seconds since 1970 UTC.
const WORLD_SECONDS: f64 = 1_734_724_800.0;
/// The file in the folder of a world that names its moderators.
const MODERATORS_FILE: &str = "moderators.txt";
/// How far north of its player each car stands, in metres.
const CAR_AHEAD_M: f64 = 3.0;

/// Places along the streets that buses take, as far apart as so many allow.
fn places(count: usize) -> Vec<Geodetic> {
    let along: Vec<DVec3> = bus_lines()
        .iter()
        .flat_map(|line| line.way().to_vec())
        .collect();
    let Some(first) = along.first().copied() else {
        return Vec::new();
    };
    // Each next one is the farthest from all those there are.
    let mut chosen = vec![first];
    while chosen.len() < count {
        let away_m = |at: &DVec3| {
            let each = chosen.iter().map(|it| (*it - *at).length());
            each.fold(f64::INFINITY, f64::min)
        };
        let farthest = along.iter().max_by(|a, b| away_m(a).total_cmp(&away_m(b)));
        chosen.push(farthest.copied().unwrap_or(first));
    }
    chosen.into_iter().map(Geodetic::from_ecef).collect()
}

/// The world of so many players, the first of whose devices has the number `first_token`.
fn world(players: usize, first_token: u64) -> SaveGame {
    let mut world = SaveGame {
        is_a_servers: true,
        world_seconds: WORLD_SECONDS,
        health: 1.0,
        ..SaveGame::default()
    };
    for (index, place) in places(players).into_iter().enumerate() {
        world.players.push(KeptPlayer {
            token: first_token + index as u64,
            latitude_rad: place.latitude_rad,
            longitude_rad: place.longitude_rad,
            health: 1.0,
            belongings: vec![("jetpack".to_owned(), 1)],
            in_use: vec!["jetpack".to_owned()],
            last_here_s: WORLD_SECONDS,
            ..KeptPlayer::default()
        });
        let ahead = LocalFrame::at(place).to_world(DVec3::new(0.0, 0.0, -CAR_AHEAD_M));
        let ahead = Geodetic::from_ecef(ahead);
        world.other_cars.push(SavedCar {
            latitude_rad: ahead.latitude_rad,
            longitude_rad: ahead.longitude_rad,
            height_m: None,
            heading_rad: 0.0,
            health: 1.0,
            look: None,
            fit: CarFit::default(),
            boot: Vec::new(),
        });
    }
    world
}

/// Writes that world into `folder`, and says so.
pub(crate) fn write(folder: &str, players: usize, first_token: u64) -> Result<String, String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{folder}: {error}"))?;
    let mut store = FileStorage::new(std::path::Path::new(folder));
    store.write(REQUESTED_SAVE, world(players, first_token).encode());
    store.settle();
    for response in store.poll() {
        response
            .result
            .map_err(|error| format!("{folder}: {error:?}"))?;
    }
    let mut moderators = ModeratorList::default();
    for index in 0..players {
        moderators.appoint(first_token + index as u64, &format!("Guest {}", index + 1));
    }
    let list = std::path::Path::new(folder).join(MODERATORS_FILE);
    std::fs::write(&list, moderators.to_text())
        .map_err(|error| format!("{}: {error}", list.display()))?;
    Ok(format!(
        "{players} players are spread in {folder}: start earth-server with --world {folder}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_far_apart_and_the_world_reads() {
        let world = world(32, 100);
        let again = SaveGame::decode(&world.encode()).unwrap();
        assert_eq!(again.players.len(), 32);
        assert_eq!(again.other_cars.len(), 32);
        let at = |it: &KeptPlayer| Geodetic::new(it.latitude_rad, it.longitude_rad, 0.0).to_ecef();
        for (index, one) in again.players.iter().enumerate() {
            for other in &again.players[index + 1..] {
                assert!((at(one) - at(other)).length() > 400.0);
            }
        }
    }
}
