//! The pier: the sign over its entrance, the carousel building and the
//! drop tower. The coaster has a file of its own, and the big wheel is
//! open-world's.

use crate::kit::{Kit, Opening, Wall, paint};
use ow_assembly::{Piece, PieceShape, lettering};
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;

/// How far the sign's posts are from the middle of the roadway, in metres.
const SIGN_HALF_M: f32 = 6.3;
/// The underside of the sign at the posts and how much higher it is in the
/// middle, and how high the board is, in metres: 12 feet and up to 20.
const SIGN_UNDER_M: f32 = 3.7;
const SIGN_RISE_M: f32 = 0.9;
const SIGN_BOARD_M: f32 = 1.75;
/// The light of the sign's neon tubes and letters after dark, in candela per
/// square metre: soft enough that each keeps its colour.
const TUBE_LIGHT: [f32; 3] = [0.6, 3.6, 4.2];
const NAME_LIGHT: [f32; 3] = [5.0, 4.6, 3.7];
const PIER_LIGHT: [f32; 3] = [5.0, 2.2, 0.2];

/// How high the sign's lower edge is, a distance from its middle.
fn sign_edge_m(aside: f32) -> f32 {
    SIGN_UNDER_M + SIGN_RISE_M * (1.0 - (aside / SIGN_HALF_M).powi(2))
}

/// Which way the sign's board leans a distance from its middle, in radians.
fn sign_lean_rad(aside: f32) -> f32 {
    (-2.0 * SIGN_RISE_M * aside / SIGN_HALF_M.powi(2)).atan()
}

/// The arched sign over the way on to the pier. Its front is the side seen
/// from the city; it reads the same from the pier. The words are our own.
pub(crate) fn sign() -> LandmarkModel {
    /// How many straight pieces the arch is made of.
    const PIECES: u16 = 18;
    let blue = paint([24, 74, 158]);
    let pale = paint([214, 226, 236]);
    let white = paint([255, 246, 226]);
    let neon = paint([64, 214, 226]);
    let amber = paint([255, 186, 52]);
    let mut kit = Kit::default();
    for side in [-1.0, 1.0] {
        let x = side * SIGN_HALF_M;
        kit.slab(
            [x - 0.45, x + 0.45],
            [0.0, 0.7],
            [-0.45, 0.45],
            paint([176, 170, 158]),
        );
        kit.slab([x - 0.22, x + 0.22], [0.7, 5.9], [-0.22, 0.22], blue);
        kit.slab([x - 0.3, x + 0.3], [5.9, 6.05], [-0.3, 0.3], pale);
        kit.dome(Vec3::new(x, 6.05, 0.0), 0.5, 0.45, white);
        for z in [-0.24, 0.24] {
            let tube = Piece::block(Vec3::new(x, 3.3, z), Vec3::new(0.06, 4.8, 0.05), neon);
            kit.add(tube.glowing(TUBE_LIGHT));
        }
    }
    let wide = SIGN_HALF_M * 2.0 / f32::from(PIECES);
    for index in 0..PIECES {
        let x = -SIGN_HALF_M + (f32::from(index) + 0.5) * wide;
        let turned = Quat::from_rotation_z(sign_lean_rad(x));
        let at = |up: f32, out: f32| Vec3::new(x, sign_edge_m(x) + up, out);
        let mut bar = |up: f32, high: f32, thick: f32, color: [f32; 4]| {
            let size = Vec3::new(wide * 1.04, high, thick);
            kit.add(Piece::block(at(up, 0.0), size, color).turned(turned));
        };
        bar(SIGN_BOARD_M * 0.5, SIGN_BOARD_M, 0.3, blue);
        bar(0.0, 0.1, 0.4, pale);
        bar(SIGN_BOARD_M, 0.1, 0.4, pale);
        for up in [0.12, SIGN_BOARD_M - 0.12] {
            for out in [-0.18, 0.18] {
                let tube = Piece::block(at(up, out), Vec3::new(wide * 1.04, 0.05, 0.05), neon);
                kit.add(tube.turned(turned).glowing(TUBE_LIGHT));
            }
        }
    }
    for (words, high, up, color, light) in [
        ("SANTA MONICA", 0.72, 1.12, white, NAME_LIGHT),
        ("PIER", 0.5, 0.42, amber, PIER_LIGHT),
    ] {
        for (out, turned) in [
            (-0.18, Quat::IDENTITY),
            (0.18, Quat::from_rotation_y(std::f32::consts::PI)),
        ] {
            for piece in lettering(words, high, 0.08, color) {
                // Each stroke is carried round the arch.
                let flat = piece.carried(Vec3::ZERO, turned);
                let x = flat.center.x;
                let lean = Quat::from_rotation_z(sign_lean_rad(x));
                let stroke = Piece {
                    center: Vec3::new(0.0, flat.center.y, 0.0),
                    ..flat
                };
                kit.add(
                    stroke
                        .carried(Vec3::new(x, sign_edge_m(x) + up, out), lean)
                        .glowing(light),
                );
            }
        }
    }
    kit.finish("pier sign")
}

/// The carousel building of 1916: a square hall two storeys high with an
/// eight-sided tower at each corner, under a tent roof that rises to a
/// lantern and an onion dome.
pub(crate) fn hippodrome() -> LandmarkModel {
    const HALF_M: f32 = 14.2;
    const WALLS_M: f32 = 8.0;
    const TOWER_M: f32 = 4.8;
    let cream = paint([236, 218, 178]);
    let trim = paint([250, 244, 228]);
    let teal = paint([54, 118, 128]);
    let maroon = paint([134, 48, 44]);
    let roof = paint([148, 142, 134]);
    let gold = paint([218, 172, 62]);
    let mut kit = Kit::default();
    kit.slab([-HALF_M, HALF_M], [0.0, WALLS_M], [-HALF_M, HALF_M], cream);
    let arch = Opening {
        wide: 2.1,
        high: 2.2,
        arched: true,
        frame: trim,
        lit: true,
    };
    let above = Opening {
        wide: 0.8,
        high: 1.3,
        ..arch
    };
    for wall in Wall::of_box([-HALF_M, HALF_M], [-HALF_M, HALF_M]) {
        // Seven bays between the towers, each with a wide arch below and a
        // pair of arched windows over it.
        let bays = [TOWER_M * 0.55, wall.long - TOWER_M * 0.55];
        let bay = (bays[1] - bays[0]) / 7.0;
        wall.openings(&mut kit, bays, 0.35, 7, &arch);
        wall.openings(&mut kit, bays, 5.1, 14, &above);
        wall.slab(&mut kit, [0.0, wall.long], [0.0, 0.3], [0.0, 0.1], maroon);
        wall.slab(&mut kit, [0.0, wall.long], [4.35, 4.65], [0.0, 0.18], teal);
        wall.slab(
            &mut kit,
            [0.0, wall.long],
            [WALLS_M - 0.35, WALLS_M + 0.5],
            [-0.3, 0.25],
            trim,
        );
        wall.slab(
            &mut kit,
            [0.0, wall.long],
            [WALLS_M - 0.5, WALLS_M - 0.3],
            [0.0, 0.3],
            teal,
        );
        for post in 0..8_u8 {
            let at = bays[0] + bay * f32::from(post);
            wall.slab(
                &mut kit,
                [at - 0.16, at + 0.16],
                [0.3, WALLS_M - 0.4],
                [0.0, 0.14],
                trim,
            );
        }
        // Small half domes stand over the second, fourth and sixth bays.
        for middle in [1.5, 3.5, 5.5] {
            let at = bays[0] + bay * middle;
            wall.shape(
                &mut kit,
                PieceShape::Dome,
                [at - 1.1, at + 1.1],
                [WALLS_M + 0.5, WALLS_M + 1.5],
                [-0.9, 0.3],
                teal,
            );
        }
    }
    for x in [-HALF_M, HALF_M] {
        for z in [-HALF_M, HALF_M] {
            let at = |up: f32| Vec3::new(x, up, z);
            kit.prism(8, at(0.0), TOWER_M, 11.2, 1.0, cream);
            for up in [4.35, WALLS_M - 0.35, 10.9] {
                kit.prism(8, at(up), TOWER_M + 0.4, 0.35, 1.0, trim);
            }
            kit.prism(8, at(0.0), TOWER_M + 0.2, 0.3, 1.0, maroon);
            // Windows on each side of the eight, on each storey.
            for side in 0..8_u8 {
                let turned = Quat::from_rotation_y(f32::from(side) * std::f32::consts::FRAC_PI_4);
                let half = TOWER_M * 0.5;
                let wall = Wall::new([-half, -half], [half, -half]);
                let mut face = Kit::default();
                for sill in [1.1, 5.1, 8.9] {
                    wall.opening(&mut face, half, sill, &above);
                }
                kit.add_all(face.into_pieces(), at(0.0), turned);
            }
            kit.dome(at(11.25), TOWER_M + 0.1, 2.0, teal);
            kit.prism(8, at(13.2), 0.5, 0.5, 1.0, trim);
            kit.prism(8, at(13.7), 0.35, 1.2, 0.0, gold);
        }
    }
    // The tent roof, the lantern and the onion dome.
    kit.prism(4, Vec3::Y * WALLS_M, HALF_M * 2.0 - 0.8, 4.4, 0.24, roof);
    let lantern = Vec3::Y * (WALLS_M + 4.2);
    kit.prism(8, lantern, 6.0, 2.3, 1.0, cream);
    for side in 0..8_u8 {
        let turned = Quat::from_rotation_y(f32::from(side) * std::f32::consts::FRAC_PI_4);
        let wall = Wall::new([-3.0, -3.0], [3.0, -3.0]);
        let mut face = Kit::default();
        wall.openings(
            &mut face,
            [2.0, 4.0],
            0.6,
            2,
            &Opening {
                wide: 0.7,
                high: 0.8,
                ..above
            },
        );
        kit.add_all(face.into_pieces(), lantern, turned);
    }
    kit.prism(8, lantern + Vec3::Y * 2.3, 6.6, 0.3, 1.0, trim);
    kit.prism(8, lantern + Vec3::Y * 2.6, 6.2, 0.9, 0.55, roof);
    let onion = lantern + Vec3::Y * 3.5;
    kit.add(Piece::drum(
        onion + Vec3::Y * 0.35,
        Vec3::new(2.2, 0.7, 2.2),
        1.45,
        teal,
    ));
    kit.dome(onion + Vec3::Y * 0.7, 3.2, 1.5, teal);
    kit.add(Piece::drum(
        onion + Vec3::Y * 2.45,
        Vec3::new(1.0, 1.0, 1.0),
        0.0,
        teal,
    ));
    kit.post(onion + Vec3::Y * 2.7, 1.1, 0.08, gold);
    let mut words = lettering("CAROUSEL", 0.9, 0.12, maroon);
    for wall in Wall::of_box([-HALF_M, HALF_M], [-HALF_M, HALF_M])
        .iter()
        .take(1)
    {
        wall.slab(&mut kit, [9.0, 19.4], [4.0, 5.2], [0.1, 0.32], trim);
    }
    for piece in &mut words {
        *piece = piece.carried(Vec3::new(0.0, 4.6, -HALF_M - 0.36), Quat::IDENTITY);
    }
    kit.add_all(words, Vec3::ZERO, Quat::IDENTITY);
    kit.finish("carousel building")
}

/// The drop tower beside the wheel: a lattice mast with a ring of seats
/// at its foot.
pub(crate) fn drop_tower() -> LandmarkModel {
    const HIGH_M: f32 = 20.6;
    let steel = paint([232, 234, 236]);
    let blue = paint([30, 128, 190]);
    let yellow = paint([242, 186, 40]);
    let mut kit = Kit::default();
    kit.slab([-1.9, 1.9], [0.0, 0.35], [-1.9, 1.9], paint([120, 98, 74]));
    let half = 0.6;
    let corners = [[-half, -half], [half, -half], [half, half], [-half, half]];
    let bays = 12_u8;
    let bay = HIGH_M / f32::from(bays);
    for (index, a) in corners.iter().enumerate() {
        let b = corners[(index + 1) % corners.len()];
        let at = |corner: [f32; 2], up: f32| Vec3::new(corner[0], up, corner[1]);
        kit.add(Piece::bar(at(*a, 0.0), at(*a, HIGH_M), 0.18, steel));
        for level in 0..bays {
            let up = f32::from(level) * bay;
            let (from, to) = if level % 2 == 0 { (*a, b) } else { (b, *a) };
            kit.add(Piece::bar(at(from, up), at(to, up + bay), 0.09, steel));
            kit.add(Piece::bar(at(*a, up + bay), at(b, up + bay), 0.09, steel));
        }
        // The seats, two on each side, facing out.
        let wall = Wall::new(*a, b);
        wall.slab(&mut kit, [-0.55, 1.75], [0.9, 1.05], [0.35, 0.95], blue);
        wall.slab(&mut kit, [-0.55, 1.75], [1.05, 2.0], [0.35, 0.5], blue);
        for seat in [0.0, 0.6, 1.2] {
            wall.slab(
                &mut kit,
                [seat - 0.05, seat + 0.05],
                [1.05, 1.9],
                [0.75, 0.85],
                yellow,
            );
        }
    }
    kit.prism(8, Vec3::Y * HIGH_M, 2.4, 0.5, 1.0, blue);
    kit.prism(8, Vec3::Y * (HIGH_M + 0.5), 2.0, 0.8, 0.0, yellow);
    for level in 1..bays {
        let up = f32::from(level) * bay;
        for corner in corners {
            let at = Vec3::new(corner[0] * 1.22, up, corner[1] * 1.22);
            kit.add(Piece::block(at, Vec3::splat(0.14), yellow).lit());
        }
    }
    kit.finish("drop tower")
}
