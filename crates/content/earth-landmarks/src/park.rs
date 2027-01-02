//! Palisades Park, along the top of the bluff.

use crate::kit::{Kit, paint};
use ow_assembly::{Piece, PieceShape};
use ow_destruction::Material;
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;

/// The figure of Saint Monica at the end of Wilshire Boulevard, looking
/// inland along it: smooth and pale, 18 feet high on a low round step. A
/// plain figure in a long robe, with no likeness carved.
pub(crate) fn saint_monica() -> LandmarkModel {
    let pale = paint([226, 222, 210]);
    let step = paint([186, 180, 168]);
    let mut kit = Kit::default();
    kit.prism(16, Vec3::Y * -0.4, 4.2, 0.7, 1.0, step);
    kit.prism(16, Vec3::Y * 0.3, 2.9, 0.35, 1.0, step);
    let up = 0.65;
    let mut round = |low: f32, high: f32, wide: f32, deep: f32, top: f32| {
        kit.add(Piece::drum(
            Vec3::Y * (up + (low + high) * 0.5),
            Vec3::new(wide, high - low, deep),
            top,
            pale,
        ));
    };
    // The robe narrows up to the waist and widens to the shoulders.
    round(0.0, 2.6, 1.55, 1.25, 0.74);
    round(2.6, 3.7, 1.15, 0.92, 1.12);
    round(3.7, 3.98, 1.28, 0.9, 0.42);
    round(3.95, 4.12, 0.42, 0.42, 1.0);
    // Folds down the front and sides of the robe.
    for fold in 0..12_u8 {
        let turned = Quat::from_rotation_y(f32::from(fold) * std::f32::consts::TAU / 12.0);
        let ridge = Piece::bar(
            Vec3::new(0.0, up, -0.66),
            Vec3::new(0.0, up + 2.55, -0.5),
            0.13,
            pale,
        );
        kit.add(ridge.carried(Vec3::ZERO, turned));
    }
    // The arms, crossed at the breast.
    for side in [-1.0, 1.0] {
        let shoulder = Vec3::new(side * 0.6, up + 3.6, -0.05);
        let elbow = Vec3::new(side * 0.62, up + 2.85, -0.3);
        let hand = Vec3::new(-side * 0.18, up + 3.3, -0.62);
        kit.add(Piece::bar(shoulder, elbow, 0.26, pale));
        kit.add(Piece::bar(elbow, hand, 0.22, pale));
    }
    // The head under a veil.
    let head = Vec3::Y * (up + 4.05);
    kit.dome(head + Vec3::new(0.0, 0.22, 0.03), 0.62, 0.55, pale);
    kit.add(Piece::drum(
        head + Vec3::new(0.0, 0.14, -0.06),
        Vec3::new(0.42, 0.5, 0.42),
        1.1,
        pale,
    ));
    kit.add(Piece::new(
        PieceShape::Prism { sides: 6, top: 0.7 },
        head + Vec3::new(0.0, -0.05, 0.16),
        Vec3::new(0.95, 0.75, 0.55),
        pale,
    ));
    kit.finish("saint monica")
}

/// The redwood pergola of 1912: two rows of posts under beams and rafters,
/// with benches between the posts, 24 metres long. Its length runs along X.
pub(crate) fn pergola() -> LandmarkModel {
    let redwood = paint([112, 66, 46]);
    let dark = paint([84, 50, 36]);
    let stone = paint([156, 148, 134]);
    let green = paint([66, 98, 48]);
    let mut kit = Kit::default();
    let (half, aside) = (12.0, 1.7);
    for z in [-aside, aside] {
        for post in 0..9_u8 {
            let x = -half + f32::from(post) * 3.0;
            kit.slab(
                [x - 0.28, x + 0.28],
                [-0.7, 0.55],
                [z - 0.28, z + 0.28],
                stone,
            );
            kit.slab(
                [x - 0.13, x + 0.13],
                [0.55, 2.75],
                [z - 0.13, z + 0.13],
                redwood,
            );
        }
        for side in [-0.17, 0.17] {
            kit.slab(
                [-half - 0.7, half + 0.7],
                [2.6, 2.85],
                [z + side - 0.05, z + side + 0.05],
                redwood,
            );
        }
    }
    for rafter in 0..33_u8 {
        let x = -half + f32::from(rafter) * 0.75;
        kit.slab(
            [x - 0.05, x + 0.05],
            [2.85, 3.02],
            [-aside - 0.75, aside + 0.75],
            dark,
        );
    }
    for bay in [0_u8, 2, 5, 7] {
        let x = -half + f32::from(bay) * 3.0;
        kit.slab(
            [x + 0.4, x + 2.6],
            [0.4, 0.48],
            [aside - 0.5, aside - 0.05],
            redwood,
        );
        kit.slab(
            [x + 0.4, x + 2.6],
            [0.65, 0.95],
            [aside - 0.08, aside - 0.02],
            redwood,
        );
    }
    // What grows over it.
    for (x, z, wide) in [
        (-9.0, -1.4, 3.2),
        (-2.6, 1.0, 4.4),
        (4.8, -0.8, 3.6),
        (10.0, 1.2, 2.6),
    ] {
        kit.add(Piece::new(
            PieceShape::Dome,
            Vec3::new(x, 3.2, z),
            Vec3::new(wide, 0.55, 1.8),
            green,
        ));
    }
    kit.finish_of("pergola", Material::Wood)
}

/// The gate at the end of Idaho Avenue, of 1912: piers of rounded field
/// stone and brick with squares of tile let into them, and beams over the
/// path between.
pub(crate) fn idaho_gate() -> LandmarkModel {
    let stone = paint([146, 138, 124]);
    let light = paint([178, 170, 154]);
    let brick = paint([138, 70, 52]);
    let tile = paint([72, 112, 128]);
    let redwood = paint([112, 66, 46]);
    let mut kit = Kit::default();
    for side in [-1.0, 1.0] {
        let x = side * 2.5;
        kit.prism(4, Vec3::new(x, -0.7, 0.0), 1.7, 3.0, 0.76, stone);
        // Stones that stand out of the pier, in courses.
        for course in 0..5_u8 {
            let up = -0.1 + f32::from(course) * 0.46;
            let half = 0.8 - f32::from(course) * 0.032;
            for place in 0..12_u8 {
                let turn =
                    Quat::from_rotation_y(f32::from(place / 3) * std::f32::consts::FRAC_PI_2);
                let shift = f32::from(place % 3) - 1.0 + f32::from(course % 2) * 0.3;
                let color = if (place + course) % 3 == 0 {
                    light
                } else {
                    stone
                };
                let ball = Piece::new(
                    PieceShape::Prism { sides: 7, top: 0.7 },
                    Vec3::new(shift * 0.46, up, -half),
                    Vec3::new(0.44, 0.36, 0.3),
                    color,
                );
                kit.add(ball.carried(Vec3::X * x, turn));
            }
        }
        kit.slab([x - 0.75, x + 0.75], [2.3, 2.55], [-0.75, 0.75], brick);
        for z in [-0.9, 0.9] {
            kit.slab([x - 0.3, x + 0.3], [1.15, 1.75], [z - 0.06, z + 0.06], tile);
        }
        // A low wall out from each pier.
        kit.slab(
            [
                x + side * 0.7 - 1.3 + side * 1.3,
                x + side * 0.7 + 1.3 + side * 1.3,
            ],
            [-0.7, 0.8],
            [-0.3, 0.3],
            stone,
        );
    }
    for z in [-0.45, 0.45] {
        kit.slab([-3.7, 3.7], [2.55, 2.85], [z - 0.12, z + 0.12], redwood);
    }
    for beam in 0..9_u8 {
        let x = -3.2 + f32::from(beam) * 0.8;
        kit.slab([x - 0.07, x + 0.07], [2.85, 3.03], [-1.0, 1.0], redwood);
    }
    kit.finish("idaho gate")
}
