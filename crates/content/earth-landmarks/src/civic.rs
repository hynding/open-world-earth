//! City Hall and the clock tower by the Promenade.

use crate::kit::{Kit, Opening, Wall, paint};
use ow_assembly::{Piece, lettering};
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;
use std::f32::consts::FRAC_PI_2;

/// City Hall, of 1939: long low wings of pale concrete with squared corners
/// and fluted piers between the windows, a taller middle that steps
/// forward, a doorway framed in bright tile, and a louvred tower.
pub(crate) fn city_hall() -> LandmarkModel {
    /// How far the walls go down, for the ground slopes, in metres.
    const DOWN_M: f32 = -2.5;
    const WINGS_M: f32 = 9.6;
    let pale = paint([232, 226, 210]);
    let stone = paint([214, 206, 188]);
    let shade = paint([176, 168, 152]);
    let bronze = paint([92, 76, 54]);
    let blue = paint([26, 88, 150]);
    let yellow = paint([236, 178, 44]);
    let terracotta = paint([188, 84, 48]);
    let mut kit = Kit::default();
    let window = Opening {
        wide: 1.35,
        high: 2.1,
        arched: false,
        frame: bronze,
        lit: true,
    };
    // The front, and a wing back from each end of it.
    for (x, z) in [
        ([-36.0, 36.0], [-26.0, -4.4]),
        ([-36.0, -18.3], [-4.4, 26.6]),
        ([16.8, 32.0], [-4.4, 15.4]),
    ] {
        kit.slab(x, [DOWN_M, WINGS_M], z, pale);
        for wall in Wall::of_box(x, z) {
            let long = wall.long;
            wall.slab(&mut kit, [0.0, long], [DOWN_M, 0.9], [0.0, 0.16], stone);
            wall.slab(
                &mut kit,
                [-0.1, long + 0.1],
                [WINGS_M - 0.2, WINGS_M + 0.7],
                [-0.3, 0.12],
                pale,
            );
            wall.slab(
                &mut kit,
                [-0.12, long + 0.12],
                [WINGS_M + 0.55, WINGS_M + 0.75],
                [-0.3, 0.2],
                stone,
            );
            let bays = (long / 3.3) as u16;
            let ends = [1.2, long - 1.2];
            for sill in [1.7, 5.7] {
                wall.openings(&mut kit, ends, sill, bays, &window);
            }
            let step = (ends[1] - ends[0]) / f32::from(bays.max(1));
            for pier in 0..=bays {
                let at = ends[0] + step * f32::from(pier);
                // Two flutes to each pier.
                for half in [-0.26, 0.26] {
                    wall.slab(
                        &mut kit,
                        [at + half - 0.17, at + half + 0.17],
                        [0.9, WINGS_M - 0.5],
                        [0.0, 0.16],
                        stone,
                    );
                }
            }
        }
    }
    // The middle steps forward and up, twice.
    let (mid, front) = (11.0, -27.4);
    kit.slab([-mid, mid], [DOWN_M, 13.2], [front, -6.0], pale);
    kit.slab(
        [-mid - 0.2, mid + 0.2],
        [12.9, 13.3],
        [front - 0.2, -5.8],
        stone,
    );
    kit.slab([-7.4, 7.4], [DOWN_M, 14.6], [front - 0.8, -9.0], pale);
    kit.slab([-7.6, 7.6], [14.3, 14.7], [front - 1.0, -8.8], stone);
    let face = Wall::new([-7.4, front - 0.8], [7.4, front - 0.8]);
    let middle = face.long * 0.5;
    // Tall windows over the door, between piers.
    for at in [-4.8, -2.4, 0.0, 2.4, 4.8] {
        let tall = Opening {
            wide: 1.3,
            high: 5.6,
            ..window
        };
        face.opening(&mut kit, middle + at, 7.0, &tall);
    }
    for at in [-6.0, -3.6, -1.2, 1.2, 3.6, 6.0] {
        face.slab(
            &mut kit,
            [middle + at - 0.3, middle + at + 0.3],
            [6.4, 13.6],
            [0.0, 0.22],
            stone,
        );
    }
    // The doorway: bands of tile stepping in to bronze doors.
    for (half, high, out, color) in [
        (3.6, 5.6, 0.12, blue),
        (3.15, 5.2, 0.2, yellow),
        (2.85, 4.9, 0.28, terracotta),
        (2.55, 4.6, 0.36, blue),
        (2.2, 4.2, 0.42, bronze),
    ] {
        face.slab(
            &mut kit,
            [middle - half, middle + half],
            [0.0, high],
            [0.0, out],
            color,
        );
    }
    for at in [-1.45, 0.0, 1.45] {
        let door = Opening {
            wide: 1.15,
            high: 3.6,
            arched: false,
            frame: bronze,
            lit: true,
        };
        let mut leaf = Kit::default();
        Wall::new([-7.4, front - 1.24], [7.4, front - 1.24]).opening(
            &mut leaf,
            middle + at,
            0.15,
            &door,
        );
        kit.add_all(leaf.into_pieces(), Vec3::ZERO, Quat::IDENTITY);
    }
    // Small squares of tile up both sides of it.
    for side in [-1.0, 1.0] {
        for row in 0..9_u8 {
            let up = 0.35 + f32::from(row) * 0.56;
            let at = middle + side * 3.37;
            let color = if row % 2 == 0 { terracotta } else { yellow };
            face.slab(
                &mut kit,
                [at - 0.12, at + 0.12],
                [up, up + 0.24],
                [0.1, 0.24],
                color,
            );
        }
    }
    kit.add_all(
        lettering("CITY HALL", 0.75, 0.12, bronze),
        Vec3::new(0.0, 6.05, front - 0.88),
        Quat::IDENTITY,
    );
    for step in 0..5_u8 {
        let share = f32::from(step);
        kit.slab(
            [-4.6 - share * 0.2, 4.6 + share * 0.2],
            [DOWN_M, 0.0 - share * 0.16],
            [front - 1.8 - share * 0.4, front - 0.8],
            shade,
        );
    }
    // The tower, louvred on every side, and the mast on it.
    let tower = Vec3::new(0.0, 0.0, -16.5);
    let square = |half: f32| ([-half, half], [tower.z - half, tower.z + half]);
    for (half, low, high, color) in [
        (5.0, 14.6, 16.6, pale),
        (4.2, 16.6, 23.4, pale),
        (4.5, 23.1, 23.6, stone),
        (3.4, 23.6, 24.8, pale),
        (3.6, 24.7, 25.0, stone),
    ] {
        let (x, z) = square(half);
        kit.slab(x, [low, high], z, color);
    }
    let (x, z) = square(4.2);
    for wall in Wall::of_box(x, z) {
        for bay in [-2.4, 0.0, 2.4] {
            let at = wall.long * 0.5 + bay;
            wall.slab(
                &mut kit,
                [at - 0.9, at + 0.9],
                [17.3, 22.5],
                [0.0, 0.03],
                paint([64, 62, 58]),
            );
            for slat in 0..13_u8 {
                let up = 17.4 + f32::from(slat) * 0.4;
                wall.slab(
                    &mut kit,
                    [at - 0.9, at + 0.9],
                    [up, up + 0.18],
                    [0.0, 0.14],
                    stone,
                );
            }
        }
        for pier in [-3.7, -1.2, 1.2, 3.7] {
            let at = wall.long * 0.5 + pier;
            wall.slab(
                &mut kit,
                [at - 0.22, at + 0.22],
                [16.6, 23.1],
                [0.0, 0.22],
                stone,
            );
        }
    }
    kit.post(tower + Vec3::Y * 25.0, 5.0, 0.16, shade);
    kit.finish("city hall")
}

/// A clock face with its hands at ten past ten, looking along -Z.
fn clock(wide: f32) -> Vec<Piece> {
    let mut kit = Kit::default();
    let white = paint([248, 240, 214]);
    let dark = paint([36, 34, 32]);
    let upright = Quat::from_rotation_x(FRAC_PI_2);
    let disc = |across: f32, out: f32, color: [f32; 4]| {
        Piece::drum(
            Vec3::Z * (-out * 0.5),
            Vec3::new(across, out, across),
            1.0,
            color,
        )
        .turned(upright)
    };
    kit.add(disc(wide * 1.12, 0.12, dark));
    kit.add(disc(wide, 0.18, white).glowing([5.0, 4.4, 3.2]));
    for hour in 0..12_u8 {
        let turned = Quat::from_rotation_z(f32::from(hour) * std::f32::consts::TAU / 12.0);
        let mark = Piece::block(
            Vec3::new(0.0, wide * 0.41, -0.2),
            Vec3::new(wide * 0.035, wide * 0.11, 0.06),
            dark,
        );
        kit.add(mark.carried(Vec3::ZERO, turned));
    }
    // Seen from in front, clockwise is from up towards -X.
    for (hours, long, thick) in [(10.0 + 1.0 / 6.0, 0.27, 0.05), (2.0, 0.39, 0.035)] {
        let hand = Piece::block(
            Vec3::new(0.0, wide * long * 0.5, -0.22),
            Vec3::new(wide * thick, wide * long, 0.05),
            dark,
        );
        let turned = Quat::from_rotation_z(hours * std::f32::consts::TAU / 12.0);
        kit.add(hand.carried(Vec3::ZERO, turned));
    }
    kit.into_pieces()
}

/// The clock tower building by the Promenade, of 1930: a slender block of
/// twelve storeys with piers running its whole height, stepping in to a
/// tower with a clock on each side.
pub(crate) fn clock_tower() -> LandmarkModel {
    const DOWN_M: f32 = -1.0;
    let buff = paint([226, 212, 182]);
    let trim = paint([240, 232, 210]);
    let brown = paint([128, 96, 66]);
    let bronze = paint([78, 66, 52]);
    let green = paint([84, 132, 116]);
    let mut kit = Kit::default();
    let (x, z) = ([-15.3, 15.3], [-7.0, 8.1]);
    let block_m = 31.6;
    let storey = 2.95;
    kit.slab(x, [DOWN_M, block_m], z, buff);
    let window = Opening {
        wide: 1.15,
        high: 1.75,
        arched: false,
        frame: bronze,
        lit: true,
    };
    for wall in Wall::of_box(x, z) {
        let long = wall.long;
        let bays = (long / 2.55) as u16;
        let ends = [0.5, long - 0.5];
        let step = (ends[1] - ends[0]) / f32::from(bays.max(1));
        wall.slab(&mut kit, [0.0, long], [DOWN_M, 0.7], [0.0, 0.14], brown);
        wall.slab(&mut kit, [-0.1, long + 0.1], [4.5, 5.0], [0.0, 0.25], trim);
        let ground = Opening {
            wide: 1.8,
            high: 3.0,
            ..window
        };
        wall.openings(&mut kit, ends, 0.8, bays, &ground);
        for floor in 0..9_u8 {
            let sill = 5.8 + f32::from(floor) * storey;
            wall.openings(&mut kit, ends, sill, bays, &window);
        }
        for pier in 0..=bays {
            let at = ends[0] + step * f32::from(pier);
            wall.slab(
                &mut kit,
                [at - 0.24, at + 0.24],
                [5.0, block_m + 0.9],
                [-0.1, 0.22],
                trim,
            );
        }
        wall.slab(
            &mut kit,
            [0.0, long],
            [block_m - 0.3, block_m + 0.55],
            [-0.3, 0.12],
            buff,
        );
    }
    // The tower steps in as it rises.
    let square = |half: f32| ([-half, half], [0.5 - half, 0.5 + half]);
    for (half, low, high) in [(6.2, block_m, 35.4), (5.0, 35.4, 41.0), (3.7, 41.0, 42.8)] {
        let (x, z) = square(half);
        kit.slab(x, [low, high], z, buff);
        for wall in Wall::of_box(x, z) {
            let long = wall.long;
            wall.slab(
                &mut kit,
                [-0.1, long + 0.1],
                [high - 0.3, high + 0.3],
                [-0.3, 0.14],
                trim,
            );
            for at in [0.4, long - 0.4] {
                wall.slab(
                    &mut kit,
                    [at - 0.4, at + 0.4],
                    [low, high + 0.7],
                    [-0.4, 0.2],
                    trim,
                );
            }
        }
    }
    let (x, z) = square(6.2);
    for wall in Wall::of_box(x, z) {
        wall.openings(&mut kit, [1.2, wall.long - 1.2], block_m + 1.0, 4, &window);
    }
    for side in 0..4_u8 {
        let turned = Quat::from_rotation_y(f32::from(side) * FRAC_PI_2);
        let mut face = Kit::default();
        face.add_all(clock(3.7), Vec3::new(0.0, 38.2, -5.0), Quat::IDENTITY);
        kit.add_all(face.into_pieces(), Vec3::Z * 0.5, turned);
    }
    kit.prism(4, Vec3::new(0.0, 42.8, 0.5), 6.6, 1.7, 0.35, green);
    kit.post(Vec3::new(0.0, 44.4, 0.5), 4.2, 0.12, bronze);
    kit.finish("clock tower")
}
