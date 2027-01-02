//! The landmarks of Santa Monica and Pacific Palisades.
//!
//! Each is a model built by hand from open-world's pieces, put where the
//! map has the real one, in place of the plain block it has there. Sizes
//! come from the map's outlines and heights and from what is published of
//! each place; what neither says is ours. Shops keep their invented names,
//! and signs say only what a place is.
//!
//! The world is as it was before the fire of January 2025.

mod across;
mod arcade;
mod beach;
mod carousel;
mod civic;
mod coaster;
mod freeway;
mod hilltop;
mod kit;
mod palisades;
mod park;
mod pier;
mod shoreline;
mod stadiums;
mod stately;
mod watts;

use ow_geo::Geodetic;
use ow_runtime::{Cleared, LandmarkModel, PlacedLandmark};
use std::sync::Arc;

/// The height of the pier's deck, in metres above the ellipsoid, as in the
/// tiles.
const PIER_DECK_M: f64 = 7.2;

/// Blocks to leave out: a place inside each, in degrees north and east, and
/// the most square metres it may cover.
type Blocks = &'static [(f64, f64, f64)];

/// Where one landmark stands.
struct Site {
    name: &'static str,
    /// Degrees north and east, and metres above the ellipsoid.
    foot: (f64, f64, f64),
    /// The compass direction its front looks, in degrees.
    facing_deg: f64,
    build: fn() -> LandmarkModel,
    blocks: Blocks,
    /// The map's fences that lie wholly this near one of those blocks go with
    /// it, in metres.
    fences_m: f64,
}

/// Every landmark there is one of.
const SITES: [Site; 18] = [
    Site {
        name: "Santa Monica Pier sign",
        foot: (34.011_270, -118.495_118, 18.1),
        facing_deg: 46.0,
        build: pier::sign,
        blocks: &[],
        fences_m: 0.0,
    },
    Site {
        name: "Santa Monica Looff Hippodrome",
        foot: (34.010_083, -118.496_144, PIER_DECK_M),
        facing_deg: 315.0,
        build: pier::hippodrome,
        blocks: &[(34.010_089, -118.496_136, 1_000.0)],
        fences_m: 0.0,
    },
    Site {
        name: "roller coaster",
        foot: (34.008_424, -118.497_408, PIER_DECK_M),
        facing_deg: 317.0,
        build: coaster::coaster,
        // The station, and what stands for the higher parts of the track.
        blocks: &[
            (34.008_241, -118.497_652, 200.0),
            (34.008_350, -118.497_652, 30.0),
            (34.008_398, -118.497_673, 20.0),
            (34.008_335, -118.497_581, 20.0),
            (34.008_116, -118.497_782, 30.0),
            (34.008_651, -118.497_110, 80.0),
            (34.008_740, -118.497_038, 50.0),
        ],
        fences_m: 0.0,
    },
    Site {
        name: "Pier drop tower",
        foot: (34.008_094, -118.497_907, PIER_DECK_M),
        facing_deg: 315.0,
        build: pier::drop_tower,
        blocks: &[(34.008_094, -118.497_907, 10.0)],
        fences_m: 3.0,
    },
    // The map has three buildings in a row here, and says of none what is in
    // it: the pier's arcade is about there.
    Site {
        name: "Pier arcade",
        foot: (34.009_286, -118.497_084, PIER_DECK_M),
        facing_deg: 225.6,
        build: arcade::arcade,
        blocks: &[
            (34.009_334, -118.497_141, 100.0),
            (34.009_277, -118.497_075, 80.0),
            (34.009_229, -118.497_016, 90.0),
        ],
        fences_m: 0.0,
    },
    // The map does not have the stalls: they stand across from the arcade,
    // before a wall without a door.
    Site {
        name: "Pier game stalls",
        foot: (34.009_221, -118.497_218, PIER_DECK_M),
        facing_deg: 44.4,
        build: arcade::stalls,
        blocks: &[],
        fences_m: 0.0,
    },
    Site {
        name: "Santa Monica City Hall",
        // The floor of its lobby is clear of the highest ground inside.
        foot: (34.011_932, -118.491_424, 20.25),
        facing_deg: 224.0,
        build: civic::city_hall,
        blocks: &[(34.011_835, -118.491_537, 2_600.0)],
        fences_m: 0.0,
    },
    Site {
        name: "Clock Tower Building",
        foot: (34.015_520, -118.496_717, 23.7),
        facing_deg: 226.0,
        build: civic::clock_tower,
        blocks: &[(34.015_520, -118.496_717, 600.0)],
        fences_m: 0.0,
    },
    Site {
        name: "Statue of Saint Monica",
        foot: (34.016_632, -118.501_398, 26.8),
        facing_deg: 46.0,
        build: park::saint_monica,
        blocks: &[],
        fences_m: 0.0,
    },
    // The map does not have the pergola: it stands between Idaho and
    // Washington Avenues, and where between them is ours.
    Site {
        name: "Palisades Park pergola",
        foot: (34.020_370, -118.505_669, 36.4),
        facing_deg: 226.0,
        build: park::pergola,
        blocks: &[],
        fences_m: 0.0,
    },
    Site {
        name: "Idaho Gate",
        foot: (34.020_827, -118.506_026, 37.4),
        facing_deg: 46.0,
        build: park::idaho_gate,
        blocks: &[],
        fences_m: 0.0,
    },
    Site {
        name: "Pacific Palisades Business Block",
        foot: (34.047_389, -118.526_237, 98.6),
        facing_deg: 45.0,
        build: palisades::business_block,
        blocks: &[(34.047_389, -118.526_237, 2_400.0)],
        fences_m: 0.0,
    },
    Site {
        name: "Will Rogers' ranch house",
        foot: (34.054_930, -118.512_562, 137.4),
        facing_deg: 115.0,
        build: palisades::ranch_house,
        blocks: &[(34.055_028, -118.512_507, 750.0)],
        fences_m: 0.0,
    },
    Site {
        name: "Will Rogers' stable",
        foot: (34.056_627, -118.513_224, 151.0),
        facing_deg: 126.0,
        build: palisades::stable,
        blocks: &[(34.056_627, -118.513_224, 900.0)],
        fences_m: 0.0,
    },
    // On the middle of the roadway, which the frame spans.
    Site {
        name: "Freeway sign for Cloverfield Boulevard",
        foot: (34.025_846, -118.464_638, 51.1),
        facing_deg: 72.0,
        build: freeway::cloverfield,
        blocks: &[],
        fences_m: 0.0,
    },
    Site {
        name: "Freeway sign for Lincoln Boulevard",
        foot: (34.019_168, -118.480_017, 27.0),
        facing_deg: 46.0,
        build: freeway::lincoln,
        blocks: &[],
        fences_m: 0.0,
    },
    Site {
        name: "Freeway sign for 20th Street",
        foot: (34.020_539, -118.478_049, 29.0),
        facing_deg: 225.0,
        build: freeway::twentieth,
        blocks: &[],
        fences_m: 0.0,
    },
    Site {
        name: "Freeway sign for Centinela Avenue",
        foot: (34.025_438, -118.465_579, 49.7),
        facing_deg: 252.0,
        build: freeway::centinela,
        blocks: &[],
        fences_m: 0.0,
    },
];

/// The lifeguard towers, as the map has them: degrees north and east, the
/// height of the sand in metres above the ellipsoid, and the compass
/// direction of the sea in degrees.
const LIFEGUARD_TOWERS: [(f64, f64, f64, f64); 11] = [
    (34.009_614, -118.498_646, 3.7, 225.0),
    (34.010_572, -118.499_743, 4.1, 225.0),
    (34.011_780, -118.500_978, 3.9, 225.0),
    (34.013_088, -118.502_370, 4.1, 225.0),
    (34.014_341, -118.503_738, 3.9, 225.0),
    (34.015_816, -118.505_427, 4.0, 225.0),
    (34.017_382, -118.507_284, 4.1, 224.0),
    (34.018_555, -118.508_625, 4.3, 222.0),
    (34.028_056, -118.521_671, 4.0, 213.0),
    (34.030_250, -118.525_021, 3.9, 210.0),
    (34.011_013, -118.498_799, 3.8, 225.0),
];
/// The most square metres the block the map has for one covers.
const TOWER_MOST_M2: f64 = 30.0;

/// The foot of each lifeguard tower, and the compass direction of the sea from it, in
/// radians.
pub fn lifeguard_towers() -> impl Iterator<Item = (Geodetic, f64)> {
    LIFEGUARD_TOWERS
        .iter()
        .map(|(north, east, sand_m, sea_deg)| {
            (
                Geodetic::from_degrees(*north, *east, *sand_m),
                sea_deg.to_radians(),
            )
        })
}

/// The landmarks of the world, for the viewer to draw and the server to
/// make solid.
pub fn landmarks() -> Vec<PlacedLandmark> {
    let tower = Arc::new(beach::lifeguard_tower());
    let towers = LIFEGUARD_TOWERS
        .iter()
        .map(|(north, east, sand_m, sea_deg)| {
            let foot = Geodetic::from_degrees(*north, *east, *sand_m);
            PlacedLandmark {
                name: "Lifeguard tower".to_owned(),
                foot,
                facing_rad: sea_deg.to_radians(),
                model: Arc::clone(&tower),
                cleared: vec![Cleared::at(foot, TOWER_MOST_M2)],
            }
        });
    SITES
        .iter()
        .chain(&across::SITES)
        .map(|site| PlacedLandmark {
            name: site.name.to_owned(),
            foot: Geodetic::from_degrees(site.foot.0, site.foot.1, site.foot.2),
            facing_rad: site.facing_deg.to_radians(),
            model: Arc::new((site.build)()),
            cleared: site
                .blocks
                .iter()
                .map(|(north, east, most_m2)| {
                    Cleared::at(Geodetic::from_degrees(*north, *east, 0.0), *most_m2)
                        .with_fences(site.fences_m)
                })
                .collect(),
        })
        .chain(towers)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_math::Vec3;

    #[test]
    fn every_landmark_is_sound() {
        for landmark in landmarks() {
            let name = &landmark.name;
            let pieces = landmark.model.pieces();
            assert!(pieces.len() > 20, "{name} has only {} pieces", pieces.len());
            // A mesh this size is drawn in one go on the least machine.
            assert!(pieces.len() < 9_000, "{name} has {} pieces", pieces.len());
            for piece in &pieces {
                assert!(piece.center.is_finite() && piece.size.is_finite(), "{name}");
                assert!(piece.size.min(Vec3::splat(1.0)).length() > 0.0, "{name}");
                assert!(
                    piece.size.x > 0.0 && piece.size.y > 0.0 && piece.size.z > 0.0,
                    "{name}: a piece at {:?} has no thickness",
                    piece.center
                );
                assert!(
                    piece.color.iter().all(|c| (0.0..=1.0).contains(c)),
                    "{name}"
                );
            }
            let lowest = pieces
                .iter()
                .map(|piece| piece.center.y - piece.size.y * 0.5)
                .fold(f32::MAX, f32::min);
            assert!(lowest <= 0.0, "{name} floats {lowest} m up");
            assert!(landmark.foot.height_m > 0.0 && landmark.foot.height_m < 400.0);
        }
    }

    #[test]
    fn they_are_as_high_as_the_map_and_the_books_say() {
        let high = |name: &str| {
            let list = landmarks();
            let one = list.iter().find(|it| it.name == name).unwrap();
            one.model
                .pieces()
                .iter()
                .map(|piece| piece.center.y + piece.size.y * 0.5)
                .fold(0.0, f32::max)
        };
        assert!((high("Santa Monica Looff Hippodrome") - 18.2).abs() < 1.5);
        assert!((high("Clock Tower Building") - 46.0).abs() < 3.0);
        assert!((high("Santa Monica City Hall") - 29.1).abs() < 1.5);
        assert!((high("Will Rogers' stable") - 11.3).abs() < 0.5);
        assert!((high("Statue of Saint Monica") - 5.5).abs() < 0.6);
        assert!((high("Santa Monica Pier sign") - 6.4).abs() < 0.5);
        assert!((high("Los Angeles City Hall") - 138.0).abs() < 3.0);
        assert!((high("Union Station") - 39.0).abs() < 3.0);
        assert!((high("Central Library") - 57.0).abs() < 2.0);
        assert!((high("Theme Building") - 41.0).abs() < 2.0);
        assert!((high("Watts Towers") - 30.3).abs() < 1.0);
        assert!((high("Pasadena City Hall") - 62.0).abs() < 2.0);
        assert!((high("Point Vicente Lighthouse") - 20.4).abs() < 1.0);
    }

    /// Fails if someone 1.8 m tall and 0.6 m across cannot go straight
    /// from one place to another, feet first.
    fn walks(name: &str, from: Vec3, to: Vec3) {
        let list = landmarks();
        let one = list.iter().find(|it| it.name == name).unwrap();
        let steps = (from.distance(to) / 0.05).ceil() as u16;
        for piece in one.model.pieces() {
            for step in 0..=steps {
                let feet = from.lerp(to, f32::from(step) / f32::from(steps));
                // Steps this high are walked up.
                for up in [0.45, 0.9, 1.35, 1.8] {
                    for side in [Vec3::X, Vec3::Z, Vec3::ZERO] {
                        for way in [-0.3, 0.3] {
                            let at = feet + Vec3::Y * up + side * way;
                            let in_piece = piece.rotation.inverse().rotate(at - piece.center);
                            let half = piece.size * 0.5;
                            assert!(
                                in_piece.x.abs() > half.x
                                    || in_piece.y.abs() > half.y
                                    || in_piece.z.abs() > half.z,
                                "{name}: {piece:?} is in the way at {at:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_open_ones_can_be_walked_into() {
        let carousel = "Santa Monica Looff Hippodrome";
        for out in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
            walks(carousel, out * 18.0, out * 10.5);
        }
        let lobby = "Santa Monica City Hall";
        walks(lobby, Vec3::Z * -32.0, Vec3::Z * -14.5);
        // Up the ramp, across the deck and in.
        let tower = "Lifeguard tower";
        let (deck, inside) = (Vec3::new(-0.8, 1.7, 2.1), Vec3::new(-0.8, 1.7, 0.6));
        walks(tower, Vec3::new(-0.8, 0.0, 7.4), deck);
        walks(tower, deck, inside);
        let rooms = |name: &str| {
            let list = landmarks();
            let one = list.iter().find(|it| it.name == name).unwrap();
            one.model.rooms.len()
        };
        assert_eq!([carousel, lobby, tower].map(rooms), [1, 1, 0]);
        // In through each doorway of the arcade, and to its other end.
        let arcade = "Pier arcade";
        for x in [-6.5, 6.5] {
            walks(arcade, Vec3::new(x, 0.03, -6.0), Vec3::new(x, 0.03, -1.0));
        }
        let end = Vec3::new(-16.0, 0.03, 0.0);
        walks(arcade, end, Vec3::new(-11.9, 0.03, 0.0));
        walks(
            arcade,
            Vec3::new(-11.9, 0.03, -1.0),
            Vec3::new(9.5, 0.03, -1.0),
        );
    }

    #[test]
    fn there_is_room_to_play_at_every_stand() {
        let mut kinds = std::collections::BTreeSet::new();
        for name in ["Pier arcade", "Pier game stalls"] {
            let list = landmarks();
            let one = list.iter().find(|it| it.name == name).unwrap();
            for spot in &one.model.games {
                if let ow_runtime::GameStand::Game(kind) = spot.stand {
                    kinds.insert(kind);
                }
                // The roof of a stall is over whoever stands there.
                if name != "Pier arcade" {
                    continue;
                }
                // Where whoever plays stands, and a step back from there.
                walks(
                    name,
                    spot.place(Vec3::new(0.0, 0.0, 1.0)),
                    spot.place(Vec3::new(0.0, 0.0, 0.45)),
                );
            }
        }
        assert_eq!(kinds.len(), ow_runtime::PierGameKind::ALL.len());
    }

    #[test]
    fn townspeople_come_and_go_through_no_wall() {
        use ow_assembly::{RideRun, Solid, TownspersonAt};
        for landmark in landmarks() {
            let solids: Vec<Solid> = landmark.model.pieces().iter().map(Solid::of).collect();
            for ride in &landmark.model.rides {
                let mut run = RideRun::default();
                let mut walked = 0;
                for step in 0..ride.lap_s() as u16 * 2 {
                    let now_s = f64::from(step) * 0.5;
                    run.step(ride, now_s, true);
                    for person in ride.townspeople(&run, now_s, true, 1.0, 5) {
                        let TownspersonAt::Foot { at, .. } = person.at else {
                            continue;
                        };
                        walked += 1;
                        let chest = at + Vec3::Y * 1.2;
                        let hit = solids
                            .iter()
                            .find(|it| it.nearest(chest).distance(chest) < 0.1);
                        assert!(hit.is_none(), "{} at {at:?}: {hit:?}", landmark.name);
                    }
                }
                assert!(walked > 50, "{}: {walked}", landmark.name);
            }
        }
    }

    #[test]
    fn what_can_break_does_not_come_down_whole() {
        use ow_assembly::Holding;
        use std::collections::BTreeSet;
        for landmark in landmarks() {
            if landmark.model.made_of.is_none() {
                continue;
            }
            let pieces = landmark.model.pieces();
            let name = &landmark.name;
            assert!(pieces.len() <= 4_096, "{name} has {} pieces", pieces.len());
            let holding = Holding::new(&pieces);
            // Any one post near the ground is not all that holds it up.
            let low = (0..).zip(&pieces).filter(|(_, piece)| {
                piece.center.y - piece.size.y * 0.5 < 0.5 && piece.extent_m() > 0.6
            });
            let worst = low
                .map(|(index, _)| holding.falls(&BTreeSet::from([index])).len())
                .max()
                .unwrap_or(0);
            println!("{name}: {} pieces, {worst} fall", pieces.len());
            assert!(
                worst * 3 < pieces.len(),
                "{name}: {worst} of {}",
                pieces.len()
            );
        }
    }

    #[test]
    fn landmarks_that_are_alike_share_a_model() {
        let list = landmarks();
        let towers: Vec<_> = list
            .iter()
            .filter(|it| it.name == "Lifeguard tower")
            .collect();
        assert_eq!(towers.len(), LIFEGUARD_TOWERS.len());
        assert!(
            towers
                .iter()
                .all(|it| Arc::ptr_eq(&it.model, &towers[0].model))
        );
    }
}
