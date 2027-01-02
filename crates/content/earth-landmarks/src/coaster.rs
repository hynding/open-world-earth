//! The roller coaster on the pier, along the edge south of the big wheel.
//!
//! The map has its station and a few of its towers. The route between them
//! is ours: about as long and as high as the real one, with a drop, two
//! turns of a spiral at each end and hops in between, on the strip of deck
//! those towers stand in.

use crate::kit::{Kit, Wall, paint};
use ow_assembly::{Piece, PieceShape, Ride, Track, TrackError, TrackLook, TrackShape, Train};
use ow_destruction::Material;
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;

/// The places the rails go through, in metres: X along the pier towards the
/// land, Y up from the deck, Z towards the sea to the south. The first is
/// the middle of the station.
const THROUGH: [[f32; 3]; 71] = [
    [0.00, 3.50, 6.00],
    [10.00, 3.50, 6.00],
    [25.00, 10.20, 6.00],
    [38.00, 16.20, 6.00],
    [41.49, 16.60, 5.65],
    [43.87, 16.40, 4.02],
    [45.17, 16.20, 1.44],
    [45.06, 16.00, -1.44],
    [43.58, 15.80, -3.92],
    [41.09, 15.60, -5.38],
    [29.00, 11.40, -5.60],
    [17.00, 5.60, -5.60],
    [7.00, 4.50, -5.60],
    [-4.00, 8.20, -5.60],
    [-14.00, 10.40, -5.60],
    [-25.00, 10.30, -5.60],
    [-34.00, 10.00, -5.60],
    [-36.80, 9.74, -4.85],
    [-38.85, 9.49, -2.80],
    [-39.60, 9.23, -0.00],
    [-38.85, 8.98, 2.80],
    [-36.80, 8.72, 4.85],
    [-34.00, 8.47, 5.60],
    [-31.20, 8.21, 4.85],
    [-29.15, 7.96, 2.80],
    [-28.40, 7.70, 0.00],
    [-29.15, 7.44, -2.80],
    [-31.20, 7.19, -4.85],
    [-34.00, 6.93, -5.60],
    [-36.80, 6.68, -4.85],
    [-38.85, 6.42, -2.80],
    [-39.60, 6.17, -0.00],
    [-38.85, 5.91, 2.80],
    [-36.80, 5.66, 4.85],
    [-34.00, 5.40, 5.60],
    [-26.00, 5.70, 4.40],
    [-15.00, 7.60, 1.60],
    [-6.00, 5.70, 0.90],
    [3.00, 7.20, 0.90],
    [12.00, 6.20, 1.40],
    [21.00, 6.80, 3.60],
    [30.00, 6.90, 4.70],
    [32.35, 6.64, 4.07],
    [34.07, 6.38, 2.35],
    [34.70, 6.12, 0.00],
    [34.07, 5.86, -2.35],
    [32.35, 5.59, -4.07],
    [30.00, 5.33, -4.70],
    [27.65, 5.07, -4.07],
    [25.93, 4.81, -2.35],
    [25.30, 4.55, -0.00],
    [25.93, 4.29, 2.35],
    [27.65, 4.03, 4.07],
    [30.00, 3.77, 4.70],
    [32.35, 3.51, 4.07],
    [34.07, 3.24, 2.35],
    [34.70, 2.98, 0.00],
    [34.07, 2.72, -2.35],
    [32.35, 2.46, -4.07],
    [30.00, 2.20, -4.70],
    [20.00, 2.20, -3.60],
    [8.00, 2.20, -2.40],
    [-6.00, 2.30, -2.00],
    [-15.00, 2.50, -2.00],
    [-20.37, 2.80, -1.76],
    [-22.01, 2.92, -0.63],
    [-22.91, 3.04, 1.14],
    [-22.84, 3.16, 3.13],
    [-21.82, 3.28, 4.84],
    [-20.10, 3.40, 5.85],
    [-11.00, 3.50, 6.00],
];
/// Which of those the chain takes hold at and lets go at.
const LIFT: (usize, usize) = (1, 3);
/// How high the station's floor is over the deck, in metres.
const STATION_FLOOR_M: f32 = 3.0;
/// How far apart the rails are, in metres.
const GAUGE_M: f32 = 1.0;
/// How many cars a train has, and how far apart they are, in metres.
const CARS: usize = 5;
const CAR_SPACING_M: f32 = 2.7;
/// Where the three benches of a car are, in metres from its middle, the
/// front one first.
const BENCHES_M: [f32; 3] = [-0.6, 0.15, 0.9];
/// How far to each side of the middle riders are, and how high the floor
/// they have their feet on is over the rails, in metres.
const SEAT_ASIDE_M: f32 = 0.34;
const CAR_FLOOR_M: f32 = 0.45;
/// How far to the left of the rails riders get on and off, on the platform
/// with the steps, in metres.
const DOOR_M: f32 = 2.2;
/// How high the platforms' tops are over their floor level, in metres.
const PLATFORM_TOP_M: f32 = 0.2;
/// How people get to the platform, in metres: in under the track, round to the
/// foot of the steps and up them.
const WAY: [[f32; 3]; 6] = [
    [-17.4, 0.0, -17.0],
    [-17.4, 0.0, 2.0],
    [-16.2, 0.0, 3.3],
    [-14.8, 0.0, 3.3],
    [-10.6, 3.2, 3.3],
    [-9.4, 3.2, 3.7],
];

fn track() -> Result<Track, TrackError> {
    Track::new(&TrackShape {
        through: THROUGH.iter().map(|at| Vec3::from_array(*at)).collect(),
        lift: LIFT,
        lift_speed_m_s: 2.2,
        drag: 0.03,
        brake_m_s2: 3.0,
        stands_s: 35.0,
        bank_most_rad: 0.95,
    })
}

/// A car for six: a tub with three benches, nose first.
fn car(front: bool) -> Vec<Piece> {
    let red = paint([196, 38, 34]);
    let yellow = paint([242, 186, 40]);
    let dark = paint([40, 42, 46]);
    let mut kit = Kit::default();
    kit.slab([-0.55, 0.55], [0.08, 0.3], [-1.15, 1.15], dark);
    kit.slab([-0.75, 0.75], [0.3, 0.45], [-1.2, 1.2], red);
    for side in [-0.75, 0.67] {
        kit.slab([side, side + 0.08], [0.45, 0.95], [-1.2, 1.2], red);
        kit.slab(
            [side - 0.01, side + 0.09],
            [0.62, 0.74],
            [-1.2, 1.2],
            yellow,
        );
    }
    for bench in BENCHES_M {
        kit.slab(
            [-0.66, 0.66],
            [0.45, 0.88],
            [bench - 0.2, bench + 0.2],
            dark,
        );
        kit.slab(
            [-0.66, 0.66],
            [0.88, 1.4],
            [bench + 0.14, bench + 0.24],
            dark,
        );
    }
    if front {
        let nose = Piece::new(
            PieceShape::Gable { ridge: 0.5 },
            Vec3::new(0.0, 0.62, -1.5),
            Vec3::new(1.5, 0.65, 0.8),
            red,
        );
        kit.add(nose);
        kit.slab([-0.75, 0.75], [0.45, 0.95], [-1.28, -1.2], yellow);
        for side in [-0.45, 0.45] {
            kit.slab(
                [side - 0.1, side + 0.1],
                [0.5, 0.65],
                [-1.95, -1.85],
                yellow,
            );
        }
    }
    kit.into_pieces()
}

/// The station: a platform beside the rails under a flat roof, with steps
/// down to the deck.
fn station(kit: &mut Kit) {
    let deck = paint([120, 98, 74]);
    let steel = paint([226, 228, 230]);
    let blue = paint([32, 104, 168]);
    let yellow = paint([242, 186, 40]);
    // One platform to get on from, one to get off to.
    for z in [[2.6, 4.9], [7.1, 8.2]] {
        kit.slab(
            [-10.5, 10.5],
            [STATION_FLOOR_M - 0.25, STATION_FLOOR_M + PLATFORM_TOP_M],
            z,
            deck,
        );
        for x in [-10.0, -5.0, 0.0, 5.0, 10.0] {
            let middle = (z[0] + z[1]) * 0.5;
            kit.post(
                Vec3::new(x, 0.0, middle),
                STATION_FLOOR_M - 0.25,
                0.25,
                steel,
            );
        }
    }
    for z in [2.7, 8.1] {
        for x in [-10.0, -5.0, 0.0, 5.0, 10.0] {
            kit.post(Vec3::new(x, STATION_FLOOR_M, z), 3.4, 0.14, steel);
        }
        kit.slab([-10.5, 10.5], [4.1, 4.18], [z - 0.03, z + 0.03], steel);
    }
    kit.slab([-11.0, 11.0], [6.4, 6.6], [2.3, 8.5], blue);
    for wall in Wall::of_box([-11.0, 11.0], [2.3, 8.5]) {
        wall.slab(kit, [0.0, wall.long], [6.35, 6.95], [0.0, 0.08], yellow);
        let lamps = (wall.long / 1.2) as u16;
        for lamp in 0..lamps {
            let at = (f32::from(lamp) + 0.5) * wall.long / f32::from(lamps);
            let mut bulb = Kit::default();
            wall.slab(
                &mut bulb,
                [at - 0.08, at + 0.08],
                [6.57, 6.73],
                [0.08, 0.16],
                yellow,
            );
            kit.add_all(
                bulb.into_pieces().into_iter().map(Piece::lit),
                Vec3::ZERO,
                Quat::IDENTITY,
            );
        }
    }
    let steps = 14_u8;
    for step in 0..steps {
        let share = f32::from(step) / f32::from(steps);
        let x = -10.5 - f32::from(step) * 0.3;
        let top = (STATION_FLOOR_M + PLATFORM_TOP_M) * (1.0 - share);
        kit.slab([x - 0.3, x], [(top - 0.35).max(0.0), top], [2.7, 3.9], deck);
    }
}

/// The coaster with its train.
pub(crate) fn coaster() -> LandmarkModel {
    let mut kit = Kit::default();
    station(&mut kit);
    let Ok(track) = track() else {
        // A test holds that the route above makes a track.
        return kit.finish("coaster");
    };
    let look = TrackLook {
        gauge_m: GAUGE_M,
        rails: paint([244, 190, 36]),
        posts: paint([232, 234, 236]),
        post_every_m: 5.0,
    };
    kit.add_all(track.pieces(&look), Vec3::ZERO, Quat::IDENTITY);
    LandmarkModel {
        rides: vec![Ride::Train(Train {
            track,
            cars: (0..CARS).map(|place| car(place == 0)).collect(),
            spacing_m: CAR_SPACING_M,
            seats: BENCHES_M
                .iter()
                .flat_map(|bench| {
                    [-SEAT_ASIDE_M, SEAT_ASIDE_M]
                        // On the bench, against the back rest.
                        .map(|aside| Vec3::new(aside, CAR_FLOOR_M, bench - 0.02))
                })
                .collect(),
            door: Vec3::new(
                -DOOR_M,
                STATION_FLOOR_M + PLATFORM_TOP_M - THROUGH[0][1],
                0.0,
            ),
            way: WAY.iter().map(|at| Vec3::from_array(*at)).collect(),
        })],
        ..kit.finish_of("coaster", Material::Steel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_about_as_long_high_and_fast_as_the_real_one() {
        let track = track().unwrap();
        assert!((360.0..420.0).contains(&track.length_m()));
        assert!((13.0..17.0).contains(&track.fastest_m_s()));
        assert!((70.0..120.0).contains(&track.lap_s()), "{}", track.lap_s());
        let steps = track.length_m() as u16;
        let highest = (0..steps)
            .map(|at| track.at(f32::from(at)).at.y)
            .fold(0.0, f32::max);
        assert!((15.5..17.5).contains(&highest), "{highest}");
    }

    #[test]
    fn every_car_is_got_on_from_the_platform_or_its_top_step() {
        let model = coaster();
        let Ride::Train(train) = &model.rides[0] else {
            unreachable!("the coaster has a train");
        };
        assert_eq!(train.seats.len() * train.cars.len(), 30);
        for car in train.cars_at(0.0) {
            let door = car.at + car.rotation.rotate(train.door);
            assert!((door.y - 3.2).abs() < 0.05, "{door:?}");
            assert!((2.8..4.8).contains(&door.z), "{door:?}");
            assert!((-10.9..10.5).contains(&door.x), "{door:?}");
        }
    }

    #[test]
    fn a_train_never_meets_another_part_of_the_track() {
        let track = track().unwrap();
        let count = track.length_m() as i32;
        let places: Vec<Vec3> = (0..count).map(|at| track.at(at as f32).at).collect();
        for (i, a) in places.iter().enumerate() {
            for (j, b) in places.iter().enumerate().skip(i + 7) {
                if count - (j - i) as i32 <= 7 {
                    continue;
                }
                let aside = (a.x - b.x).hypot(a.z - b.z);
                assert!(
                    aside > 1.7 || (a.y - b.y).abs() > 2.1,
                    "{a:?} at {i} m is too near {b:?} at {j} m"
                );
            }
        }
    }

    #[test]
    fn it_keeps_clear_of_the_big_wheel_and_the_edge() {
        let track = track().unwrap();
        for at in 0..track.length_m() as u16 {
            let place = track.at(f32::from(at)).at;
            assert!(place.z.abs() < 6.6 && place.x.abs() < 46.5, "{place:?}");
        }
    }
}
