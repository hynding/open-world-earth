//! The lifeguard towers on the sand.

use crate::kit::{Hollow, Kit, Wall, paint};
use ow_assembly::{Piece, lettering};
use ow_destruction::Material;
use ow_math::{Quat, Vec3};
use ow_runtime::{Flag, FlagKind, LandmarkModel};

/// How high the deck is over the sand, in metres.
const DECK_M: f32 = 1.7;
/// How high the cabin's walls are at the back, and at the front where the
/// roof lifts towards the sea, in metres.
const BACK_M: f32 = 2.2;
const FRONT_M: f32 = 2.55;

/// How far right of the middle the ramp and the doorway are, in metres.
const RAMP_M: f32 = -0.8;
/// How thick the cabin's walls are, in metres.
const WALL_M: f32 = 0.07;

/// How far along the back wall of a cabin `cabin` metres to a side a place
/// is, for it runs from the right to the left.
fn wall_at(cabin: f32, x: f32) -> f32 {
    cabin - x
}

/// A tower of the sort that stands along the county's beaches: a pale blue
/// wooden cabin on legs, open to the view on three sides, with wide eaves, a deck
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
    // The cabin is hollow. Its front and sides are open over a sill, with
    // posts between, and its back has a doorway at the head of the ramp.
    let hut = Hollow {
        x: [-cabin, cabin],
        y: [DECK_M, DECK_M + BACK_M],
        z: [-cabin + 0.35, cabin + 0.35],
    };
    let walls = Wall::of_box(hut.x, hut.z);
    let (sill, head) = (DECK_M + 0.95, DECK_M + 2.05);
    let thick = [-WALL_M, 0.0];
    for wall in [walls[0], walls[1], walls[3]] {
        let along = [0.0, wall.long];
        wall.slab(&mut kit, along, [DECK_M, sill], thick, blue);
        wall.slab(&mut kit, along, [head, hut.y[1]], thick, blue);
        wall.slab(
            &mut kit,
            along,
            [sill - 0.03, sill + 0.03],
            [-0.12, 0.08],
            white,
        );
        for at in [0.0, wall.long * 0.5 - 0.05, wall.long - 0.1] {
            wall.slab(&mut kit, [at, at + 0.1], [sill, head], [-0.09, 0.02], white);
        }
        let band = [DECK_M + 0.55, DECK_M + 0.65];
        wall.slab(&mut kit, along, band, [0.0, 0.04], pale);
    }
    // The back wall runs from the right to the left.
    let door = [wall_at(cabin, RAMP_M + 0.42), wall_at(cabin, RAMP_M - 0.42)];
    let back = walls[2];
    for along in [[0.0, door[0]], [door[1], back.long]] {
        back.slab(&mut kit, along, hut.y, thick, blue);
    }
    back.slab(&mut kit, door, [DECK_M + 2.0, hut.y[1]], thick, blue);
    // Inside: a desk under the front sill with the log and a telephone on
    // it, a high stool, a locker, and the boards and cans of the day.
    let floor = DECK_M;
    let (front, right) = (hut.z[0] + WALL_M, hut.x[1] - WALL_M);
    kit.slab(
        [-right, right],
        [floor + 0.78, floor + 0.84],
        [front, front + 0.5],
        wood,
    );
    kit.slab(
        [-0.2, 0.15],
        [floor + 0.84, floor + 0.87],
        [front + 0.12, front + 0.38],
        paint([244, 240, 226]),
    );
    kit.slab(
        [0.55, 0.77],
        [floor + 0.84, floor + 0.94],
        [front + 0.12, front + 0.36],
        red,
    );
    kit.post(Vec3::new(0.2, floor, front + 0.85), 0.62, 0.07, white);
    kit.post(Vec3::new(0.2, floor + 0.62, front + 0.85), 0.06, 0.36, blue);
    kit.slab(
        [right - 0.45, right],
        [floor, floor + 1.7],
        [hut.z[1] - 0.95, hut.z[1] - WALL_M],
        pale,
    );
    for up in [0.45, 0.95, 1.45] {
        kit.slab(
            [right - 0.47, right - 0.45],
            [floor + up, floor + up + 0.03],
            [hut.z[1] - 0.9, hut.z[1] - WALL_M - 0.05],
            blue,
        );
    }
    for z in [0.0, 0.32] {
        let can = Vec3::new(-right + 0.14, floor + 0.05, hut.z[0] + 1.0 + z);
        kit.slab(
            [can.x - 0.1, can.x + 0.1],
            [can.y, can.y + 0.62],
            [can.z - 0.1, can.z + 0.1],
            red,
        );
    }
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
    kit.slab(hut.x, [hut.y[1], hut.y[1] + 0.18], [hut.z[0], cabin], blue);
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
    rail(&mut kit, [-deck, RAMP_M - 0.6], [edge - 0.04, edge + 0.04]);
    rail(&mut kit, [RAMP_M + 0.6, deck], [edge - 0.04, edge + 0.04]);
    for (x, z) in [
        (-edge, -edge),
        (0.0, -edge),
        (edge, -edge),
        (-edge, 0.0),
        (edge, 0.0),
        (-edge, edge),
        (RAMP_M - 0.6, edge),
        (RAMP_M + 0.6, edge),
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
            Vec3::new(RAMP_M, DECK_M - down * 0.5 - 0.05, deck + long * 0.5),
            Vec3::new(1.2, 0.1, long.hypot(down)),
            wood,
        )
        .turned(Quat::from_rotation_x(slope)),
    );
    for x in [RAMP_M - 0.55, RAMP_M + 0.55] {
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
    LandmarkModel {
        // How the surf is, for whoever goes into it.
        flags: vec![Flag {
            at: Vec3::new(1.5, DECK_M + FRONT_M + 1.45, 1.2),
            long_m: 0.95,
            high_m: 0.6,
            kind: FlagKind::Surf,
        }],
        ..kit.finish_of("lifeguard tower", Material::Wood)
    }
}
