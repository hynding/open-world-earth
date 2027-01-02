//! The Griffith Observatory above Hollywood, and the restaurant under two arches at the airport.

use crate::kit::{Kit, Opening, Wall, paint};
use ow_assembly::{Piece, PieceShape};
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;
use std::f32::consts::PI;

/// The observatory of 1935: white concrete with three domes of dark copper, the largest over the
/// slope behind, and a tall stone with the figures of six astronomers on the lawn before it.
pub(crate) fn observatory() -> LandmarkModel {
    let white = paint([238, 232, 220]);
    let trim = paint([222, 212, 194]);
    let copper = paint([74, 84, 74]);
    let rib = paint([96, 106, 92]);
    let bronze = paint([104, 80, 48]);
    let roof = paint([176, 170, 158]);
    // The ground falls away behind by this much.
    const DOWN_M: f32 = -16.0;
    let mut kit = Kit::default();
    let tall = Opening {
        wide: 1.1,
        high: 4.2,
        arched: false,
        frame: trim,
        lit: true,
    };
    // The hall in the middle, and two wings.
    for (x, z, high) in [
        ([-10.5, 10.6], [-6.0, 24.0], 9.4),
        ([-31.0, -10.5], [-3.0, 9.5], 7.2),
        ([10.6, 31.0], [-3.0, 9.5], 7.2),
        ([10.6, 30.0], [9.5, 24.0], 1.0),
        ([-15.9, 15.9], [23.0, 31.0], 1.2),
    ] {
        kit.slab(x, [DOWN_M, high], z, white);
        kit.slab(
            [x[0] + 0.5, x[1] - 0.5],
            [high, high + 0.1],
            [z[0] + 0.5, z[1] - 0.5],
            roof,
        );
        for wall in Wall::of_box(x, z) {
            let ends = [-0.1, wall.long + 0.1];
            wall.slab(
                &mut kit,
                ends,
                [high - 0.5, high + 0.9],
                [-0.5, 0.14],
                white,
            );
            if high > 5.0 {
                // A band of squares under the edge.
                let count = (wall.long / 1.1) as u16;
                for index in 0..count {
                    let at = (f32::from(index) + 0.5) * wall.long / f32::from(count);
                    let along = [at - 0.3, at + 0.3];
                    wall.slab(
                        &mut kit,
                        along,
                        [high - 0.35, high + 0.2],
                        [0.1, 0.22],
                        trim,
                    );
                }
                let bays = (wall.long / 3.4) as u16;
                wall.openings(&mut kit, [1.2, wall.long - 1.2], 1.5, bays, &tall);
            }
        }
    }
    // The way in.
    let front = Wall::new([-10.5, -6.0], [10.6, -6.0]);
    front.slab(&mut kit, [7.4, 13.7], [0.0, 10.9], [0.0, 1.5], white);
    let door = Opening {
        wide: 2.6,
        high: 5.4,
        arched: false,
        frame: bronze,
        lit: true,
    };
    Wall::new([-3.1, -7.5], [3.2, -7.5]).opening(&mut kit, 3.15, 0.1, &door);
    kit.slab([-7.0, 7.0], [-0.5, 0.1], [-12.0, -6.0], trim);
    // The terrace round the slope side, with a wall to lean on.
    kit.around(Vec3::new(0.3, 0.0, 33.5), 24, |index, kit| {
        if !(7..=17).contains(&index) {
            return;
        }
        let size = Vec3::new(5.2, -DOWN_M - 3.0, 4.0);
        let middle = (DOWN_M - 3.0) * 0.5;
        kit.add(Piece::block(Vec3::new(0.0, middle, -16.6), size, white));
        let rail = Vec3::new(5.0, 1.0, 0.35);
        kit.add(Piece::block(Vec3::new(0.0, -2.6, -18.4), rail, white));
    });
    let mut dome = |at: Vec3, wide: f32, wall_m: f32, slit: bool| {
        kit.prism(
            24,
            Vec3::new(at.x, DOWN_M, at.z),
            wide,
            wall_m - DOWN_M,
            1.0,
            white,
        );
        kit.prism(
            24,
            Vec3::new(at.x, wall_m, at.z),
            wide + 0.5,
            0.9,
            1.0,
            trim,
        );
        let foot = Vec3::new(at.x, wall_m + 0.9, at.z);
        let high = wide * 0.44;
        kit.dome(foot, wide * 0.97, high, copper);
        kit.around(foot, 16, |index, kit| {
            let place =
                |turn: f32| Vec3::new(0.0, high * 1.005 * turn.sin(), -wide * 0.49 * turn.cos());
            for step in 0..6_u8 {
                let turn = f32::from(step) * 0.25;
                kit.add(Piece::bar(
                    place(turn),
                    place(turn + 0.25),
                    wide * 0.009,
                    rib,
                ));
            }
            let size = Vec3::new(0.7, 3.2, 0.2);
            if index % 2 == 0 {
                let up = Vec3::new(0.0, wall_m * 0.45 - foot.y, -wide * 0.5);
                kit.add(Piece::block(up, size, trim));
            }
        });
        if slit {
            let place =
                |turn: f32| Vec3::new(0.0, high * 1.02 * turn.sin(), -wide * 0.495 * turn.cos());
            for step in 0..6_u8 {
                let turn = 0.12 + f32::from(step) * 0.26;
                let bar = Piece::bar(place(turn), place(turn + 0.26), 0.9, bronze);
                kit.add(bar.carried(foot, Quat::IDENTITY));
            }
        }
    };
    dome(Vec3::new(0.3, 0.0, 33.5), 27.0, 9.0, false);
    dome(Vec3::new(-29.6, 0.0, 3.4), 11.4, 7.4, true);
    dome(Vec3::new(31.2, 0.0, 3.4), 11.4, 7.4, true);
    // The stone of the astronomers.
    let lawn = Vec3::new(0.0, -0.8, -50.0);
    kit.prism(12, lawn, 9.0, 0.9, 1.0, trim);
    kit.prism(6, lawn + Vec3::Y * 0.9, 3.4, 3.6, 0.94, white);
    kit.around(lawn + Vec3::Y * 1.5, 6, |_, kit| {
        // A figure in a long gown, on a ledge.
        kit.slab([-0.5, 0.5], [0.0, 0.3], [-2.1, -1.3], trim);
        kit.prism(8, Vec3::new(0.0, 0.3, -1.75), 0.72, 2.0, 0.72, white);
        kit.dome(Vec3::new(0.0, 2.35, -1.75), 0.36, 0.42, white);
    });
    kit.prism(6, lawn + Vec3::Y * 4.5, 2.6, 0.7, 0.9, trim);
    kit.prism(6, lawn + Vec3::Y * 5.2, 1.7, 5.6, 0.55, white);
    // The hoops of the sky on top of it: one level and two upright.
    let globe = lawn + Vec3::Y * 11.5;
    const HOOP_M: f32 = 0.75;
    for hoop in 0..3_u8 {
        for step in 0..12_u8 {
            let place = |step: u8| {
                let (sin, cos) = (f32::from(step) / 12.0 * 2.0 * PI).sin_cos();
                let (a, b) = (sin * HOOP_M, cos * HOOP_M);
                globe
                    + match hoop {
                        0 => Vec3::new(a, 0.0, b),
                        1 => Vec3::new(a, b, 0.0),
                        _ => Vec3::new(0.0, a, b),
                    }
            };
            kit.add(Piece::bar(place(step), place(step + 1), 0.05, bronze));
        }
    }
    kit.finish("observatory")
}

/// The Theme Building of 1961 in the middle of the airport: a round room in the air under two
/// great arches that cross.
pub(crate) fn theme_building() -> LandmarkModel {
    const REACH_M: f32 = 51.6;
    const TOP_M: f32 = 40.6;
    let white = paint([240, 240, 236]);
    let pale = paint([216, 216, 210]);
    let glass = paint([46, 62, 72]);
    let wall = paint([196, 188, 172]);
    let mut kit = Kit::default();
    // The wall round the court, of blocks with a pattern.
    kit.around(Vec3::ZERO, 48, |index, kit| {
        if index % 12 == 6 {
            return;
        }
        kit.slab([-2.1, 2.1], [-1.5, 3.2], [-31.6, -31.2], wall);
        for block in 0..3_u8 {
            let x = -1.4 + f32::from(block) * 1.4;
            kit.slab([x - 0.5, x + 0.5], [0.4, 2.8], [-31.72, -31.1], pale);
        }
    });
    kit.prism(24, Vec3::new(0.0, -1.5, 0.0), 20.0, 6.5, 1.0, wall);
    kit.prism(24, Vec3::new(0.0, 5.0, 0.0), 21.5, 0.6, 1.0, white);
    kit.prism(16, Vec3::new(0.0, 5.6, 0.0), 8.0, 9.4, 1.0, pale);
    // The room: a shallow dish, a band of windows that lean out, and a flat roof.
    let dish = |low: f32, high: f32, from: f32, to: f32, color: [f32; 4]| {
        let size = Vec3::new(to, high - low, to);
        let middle = Vec3::Y * ((low + high) * 0.5);
        let shape = PieceShape::Prism {
            sides: 32,
            top: from / to,
        };
        // Widest at the top: made upside down.
        Piece::new(shape, middle, size, color).turned(Quat::from_rotation_x(PI))
    };
    kit.add(dish(13.6, 16.6, 12.0, 37.0, white));
    kit.add(dish(16.6, 20.4, 36.4, 39.6, glass).glowing([2.6, 1.9, 1.0]));
    kit.around(Vec3::ZERO, 32, |_, kit| {
        let (low, high) = (Vec3::new(0.0, 16.6, -18.3), Vec3::new(0.0, 20.4, -19.9));
        kit.add(Piece::bar(low, high, 0.22, white));
    });
    kit.prism(32, Vec3::new(0.0, 20.4, 0.0), 40.8, 1.1, 0.98, white);
    kit.prism(32, Vec3::new(0.0, 21.5, 0.0), 30.0, 1.4, 0.5, pale);
    // The arches, each thinner towards the top, and the lower ribs that hold the dish.
    kit.around(Vec3::ZERO, 4, |_, kit| {
        let upper = |out: f32| {
            let share = out / REACH_M;
            Vec3::new(0.0, TOP_M * (1.0 - share * share) - 0.6, -out)
        };
        const STEPS: u8 = 14;
        for step in 0..STEPS {
            // Shorter lengths where it falls steeply.
            let out = |step: u8| REACH_M * (f32::from(step) / f32::from(STEPS)).powf(0.75);
            let (from, to) = (upper(out(step)), upper(out(step + 1)));
            let thick = 1.1 + 1.5 * f32::from(step) / f32::from(STEPS);
            let on = (to - from) * 0.02;
            kit.add(Piece::bar(from - on, to + on, thick, white));
        }
        let lower = |turn: f32| {
            Vec3::new(
                0.0,
                16.0 - 17.0 * (1.0 - turn.cos()),
                -18.0 - 22.0 * turn.sin(),
            )
        };
        for step in 0..8_u8 {
            let turn = f32::from(step) * 0.196;
            kit.add(Piece::bar(lower(turn), lower(turn + 0.21), 1.3, white));
        }
    });
    kit.finish("arches at the airport")
}
