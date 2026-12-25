//! The lifeguard towers on the sand.

use crate::kit::{Kit, Opening, Wall, paint};
use ow_assembly::{Piece, lettering};
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;

/// How high the deck is over the sand, in metres.
const DECK_M: f32 = 1.7;
/// How high the cabin's walls are at the back, and at the front where the
/// roof lifts towards the sea, in metres.
const BACK_M: f32 = 2.2;
const FRONT_M: f32 = 2.55;

/// A tower of the sort that stands along the county's beaches: a pale blue
/// wooden cabin on legs, windowed on three sides, with wide eaves, a deck
/// round it and a ramp down to the sand. Its front looks out to sea.
pub(crate) fn lifeguard_tower() -> LandmarkModel {
    let blue = paint([128, 178, 206]);
    let pale = paint([196, 218, 228]);
    let white = paint([240, 242, 240]);
    let wood = paint([152, 140, 122]);
    let red = paint([204, 44, 38]);
    let mut kit = Kit::default();
    let (deck, cabin) = (2.05_f32, 1.35_f32);
    for x in [-1.7, 0.0, 1.7] {
        for z in [-1.7, 1.7] {
            // The legs go down into the sand, which is never quite level.
            kit.slab([x - 0.1, x + 0.1], [-0.8, DECK_M], [z - 0.1, z + 0.1], wood);
        }
    }
    for x in [-1.7, 1.7] {
        kit.add(Piece::bar(
            Vec3::new(x, 0.1, -1.7),
            Vec3::new(x, DECK_M - 0.2, 1.7),
            0.1,
            wood,
        ));
    }
    kit.slab([-deck, deck], [DECK_M - 0.18, DECK_M], [-deck, deck], wood);
    let walls = Wall::of_box([-cabin, cabin], [-cabin + 0.35, cabin + 0.35]);
    kit.slab(
        [-cabin, cabin],
        [DECK_M, DECK_M + BACK_M],
        [-cabin + 0.35, cabin + 0.35],
        blue,
    );
    let glass = Opening {
        wide: 2.2,
        high: 0.95,
        arched: false,
        frame: white,
        lit: false,
    };
    // Glass to the front and both sides, a door at the back.
    for wall in [walls[0], walls[1], walls[3]] {
        wall.opening(&mut kit, wall.long * 0.5, DECK_M + 1.05, &glass);
        wall.slab(
            &mut kit,
            [0.0, wall.long],
            [DECK_M + 0.55, DECK_M + 0.65],
            [0.0, 0.04],
            pale,
        );
    }
    walls[2].slab(
        &mut kit,
        [0.9, 1.8],
        [DECK_M, DECK_M + 1.95],
        [0.0, 0.05],
        white,
    );
    // The roof lifts towards the sea and reaches well past the walls.
    let (front, back) = (-2.1, 2.2);
    let rise = FRONT_M - BACK_M;
    let run = back - front;
    kit.add(
        Piece::block(
            Vec3::new(
                0.0,
                DECK_M + (FRONT_M + BACK_M) * 0.5 + 0.08,
                (front + back) * 0.5,
            ),
            Vec3::new(4.0, 0.16, run),
            white,
        )
        .turned(Quat::from_rotation_x((rise / run).atan())),
    );
    kit.slab(
        [-cabin, cabin],
        [DECK_M + BACK_M, DECK_M + BACK_M + 0.18],
        [-cabin + 0.35, cabin],
        blue,
    );
    // The rail round the deck, open at the back where the ramp comes up.
    let rail = |kit: &mut Kit, x: [f32; 2], z: [f32; 2]| {
        for up in [0.5, 0.95] {
            kit.slab(x, [DECK_M + up - 0.04, DECK_M + up + 0.04], z, white);
        }
    };
    let edge = deck - 0.06;
    rail(&mut kit, [-deck, deck], [-edge - 0.04, -edge + 0.04]);
    rail(&mut kit, [-edge - 0.04, -edge + 0.04], [-deck, deck]);
    rail(&mut kit, [edge - 0.04, edge + 0.04], [-deck, deck]);
    rail(&mut kit, [-0.7, deck], [edge - 0.04, edge + 0.04]);
    for (x, z) in [
        (-edge, -edge),
        (0.0, -edge),
        (edge, -edge),
        (-edge, 0.0),
        (edge, 0.0),
        (-edge, edge),
        (-0.7, edge),
        (edge, edge),
    ] {
        kit.slab(
            [x - 0.05, x + 0.05],
            [DECK_M, DECK_M + 1.0],
            [z - 0.05, z + 0.05],
            white,
        );
    }
    // The ramp, from the back of the deck down to the sand.
    let long = 6.4_f32;
    let down = DECK_M + 0.35;
    let slope = (down / long).atan();
    kit.add(
        Piece::block(
            Vec3::new(-1.37, DECK_M - down * 0.5 - 0.05, deck + long * 0.5),
            Vec3::new(1.2, 0.1, long.hypot(down)),
            wood,
        )
        .turned(Quat::from_rotation_x(slope)),
    );
    for x in [-1.92, -0.82] {
        let (top, foot) = (
            Vec3::new(x, DECK_M + 0.9, deck),
            Vec3::new(x, 0.75, deck + 5.6),
        );
        kit.add(Piece::bar(top, foot, 0.08, white));
        for share in [0.5, 1.0] {
            let at = top.lerp(foot, share);
            kit.slab(
                [x - 0.04, x + 0.04],
                [at.y - 1.0, at.y],
                [at.z - 0.04, at.z + 0.04],
                white,
            );
        }
    }
    // The name on the front, and the can that hangs beside it.
    let words = lettering("LIFEGUARD", 0.26, 0.04, red);
    kit.add_all(
        words,
        Vec3::new(0.0, DECK_M + 0.3, -cabin + 0.33),
        Quat::IDENTITY,
    );
    kit.slab(
        [1.0, 1.2],
        [DECK_M + 0.05, DECK_M + 0.75],
        [-1.95, -1.75],
        red,
    );
    kit.post(
        Vec3::new(1.5, DECK_M + FRONT_M - 0.1, 1.2),
        1.6,
        0.05,
        white,
    );
    kit.slab(
        [1.5, 2.1],
        [DECK_M + FRONT_M + 1.0, DECK_M + FRONT_M + 1.4],
        [1.19, 1.21],
        paint([236, 196, 40]),
    );
    kit.finish("lifeguard tower")
}
