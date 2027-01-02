//! What stands along the shore of Los Angeles: two lighthouses, a bell in its pavilion, the round
//! house at the end of a pier, the sign over a street in Venice, and a liner that is a hotel now.

use crate::kit::{Kit, Opening, Storeys, Wall, paint};
use ow_assembly::{Piece, PieceShape};
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;
use std::f32::consts::{FRAC_PI_2, PI};

/// A lantern room on a tower: a gallery with a rail, glass all round a lamp, and a roof.
fn lantern(kit: &mut Kit, at: Vec3, wide: f32, (dark, glass): ([f32; 4], [f32; 4])) {
    kit.prism(16, at, wide * 1.7, 0.25, 1.0, dark);
    kit.around(at, 12, |_, kit| {
        kit.post(Vec3::new(0.0, 0.25, -wide * 0.8), 1.0, 0.06, dark);
        let rail = Vec3::new(wide * 0.45, 0.06, 0.06);
        for up in [0.75, 1.24] {
            kit.add(Piece::block(Vec3::new(0.0, up, -wide * 0.8), rail, dark));
        }
        kit.post(Vec3::new(0.0, 0.25, -wide * 0.49), 2.5, 0.07, dark);
    });
    kit.prism(12, at + Vec3::Y * 0.25, wide, 0.7, 1.0, dark);
    let lamp = Piece::drum(
        at + Vec3::Y * 1.8,
        Vec3::new(wide * 0.45, 1.2, wide * 0.45),
        1.0,
        glass,
    );
    kit.add(lamp.glowing([14.0, 12.5, 9.0]));
    kit.prism(12, at + Vec3::Y * 2.7, wide * 1.15, 1.1, 0.15, dark);
    kit.post(at + Vec3::Y * 3.7, 0.9, 0.1, dark);
}

/// The lighthouse at Point Fermin, of 1874: a wooden house with gables and a square tower that
/// rises out of its roof.
pub(crate) fn point_fermin() -> LandmarkModel {
    let white = paint([240, 238, 228]);
    let buff = paint([214, 196, 158]);
    let roof = paint([104, 84, 74]);
    let dark = paint([48, 52, 52]);
    let brick = paint([156, 88, 68]);
    let mut kit = Kit::default();
    let look = Storeys {
        wall: white,
        trim: buff,
        window: Opening {
            wide: 0.9,
            high: 1.6,
            arched: false,
            frame: buff,
            lit: true,
        },
        floors: 2,
        foot: 0.5,
        bay: 2.5,
    };
    kit.storeys([-6.4, 6.4], [-0.6, 6.4], [-2.9, 2.9], &look);
    kit.storeys([-2.9, 2.9], [-0.6, 6.4], [-4.9, 4.9], &look);
    kit.roof([-7.2, 7.2], [6.7, 9.4], [-3.8, 3.8], 1.0, roof);
    kit.roof([-3.7, 3.7], [6.7, 9.5], [-5.8, 5.8], 1.0, roof);
    // Crossed timbers in the gables.
    for (x, z, turned) in [(0.0, 5.9, 0.0), (7.3, 0.0, FRAC_PI_2)] {
        for side in [-1.0_f32, 1.0] {
            let mut one = Kit::default();
            one.add(Piece::bar(
                Vec3::new(-1.2, 8.1, 0.0),
                Vec3::new(1.2, 8.1, 0.0),
                0.14,
                buff,
            ));
            one.slab([-0.07, 0.07], [6.9, 9.2], [-0.07, 0.07], buff);
            kit.add_all(
                one.into_pieces(),
                Vec3::new(x * side, 0.0, z * side),
                Quat::from_rotation_y(turned),
            );
        }
    }
    // The porch along the front.
    kit.slab([-6.4, 6.4], [2.9, 3.1], [-6.9, -2.9], roof);
    kit.slab([-6.4, 6.4], [-0.6, 0.15], [-6.9, -2.9], buff);
    for post in 0..6_u8 {
        let x = -6.2 + f32::from(post) * 2.48;
        kit.slab([x - 0.08, x + 0.08], [0.1, 2.9], [-6.8, -6.64], white);
    }
    kit.slab([-0.5, 0.5], [0.15, 2.3], [-4.99, -4.8], dark);
    for x in [-4.8, 4.8] {
        kit.slab([x - 0.35, x + 0.35], [6.0, 10.8], [-0.35, 0.35], brick);
    }
    let tower = Storeys {
        floors: 2,
        foot: 0.3,
        bay: 2.2,
        ..look
    };
    kit.storeys([-1.6, 1.6], [6.4, 11.0], [-1.6, 1.6], &tower);
    kit.slab([-2.2, 2.2], [11.0, 11.2], [-2.2, 2.2], buff);
    lantern(
        &mut kit,
        Vec3::new(0.0, 11.2, 0.0),
        2.2,
        (dark, paint([236, 232, 206])),
    );
    kit.finish("lighthouse at Point Fermin")
}

/// The lighthouse at Point Vicente, of 1926: a smooth white tower 20 m high.
pub(crate) fn point_vicente() -> LandmarkModel {
    let white = paint([244, 242, 234]);
    let dark = paint([54, 58, 58]);
    let red = paint([176, 92, 62]);
    let mut kit = Kit::default();
    kit.prism(24, Vec3::new(0.0, -2.0, 0.0), 7.4, 3.0, 1.0, white);
    kit.prism(24, Vec3::new(0.0, 1.0, 0.0), 6.2, 14.6, 0.72, white);
    kit.prism(24, Vec3::new(0.0, 15.4, 0.0), 5.4, 0.8, 1.0, white);
    for (up, turn) in [(4.0, 0.0), (7.6, 1.6), (11.2, 3.2)] {
        let size = Vec3::new(0.7, 1.3, 0.5);
        let out = Vec3::new(0.0, up, -3.05 + up * 0.055);
        let pane = Piece::block(out, size, dark);
        kit.add(pane.carried(Vec3::ZERO, Quat::from_rotation_y(turn)));
    }
    // The little room at its foot, where the door is.
    kit.slab([-1.6, 1.6], [-2.0, 3.0], [-5.4, -2.6], white);
    kit.roof([-1.9, 1.9], [3.0, 4.0], [-5.7, -2.4], 1.0, red);
    kit.slab([-0.5, 0.5], [0.0, 2.1], [-5.46, -5.3], dark);
    lantern(
        &mut kit,
        Vec3::new(0.0, 16.2, 0.0),
        3.2,
        (dark, paint([240, 236, 210])),
    );
    kit.finish("lighthouse at Point Vicente")
}

/// The bell that Korea gave in 1976, in its pavilion above San Pedro: twelve red columns, painted
/// beams and a tiled roof that turns up at its corners.
pub(crate) fn bell_of_friendship() -> LandmarkModel {
    let stone = paint([206, 200, 188]);
    let red = paint([166, 52, 40]);
    let green = paint([44, 126, 104]);
    let blue = paint([52, 88, 156]);
    let gold = paint([222, 168, 60]);
    let tile = paint([86, 98, 100]);
    let bronze = paint([92, 96, 74]);
    let mut kit = Kit::default();
    for (half, low, high) in [(8.4, -1.5, 0.3), (7.6, 0.3, 0.75), (6.9, 0.75, 1.2)] {
        kit.slab([-half, half], [low, high], [-half, half], stone);
    }
    let place = |index: u8| f32::from(index) * 3.5 - 5.25;
    for row in 0..4_u8 {
        for column in 0..4_u8 {
            let is_inside = (1..3).contains(&row) && (1..3).contains(&column);
            if is_inside {
                continue;
            }
            let foot = Vec3::new(place(column), 1.2, place(row));
            kit.prism(8, foot, 0.8, 0.35, 0.85, stone);
            kit.post(foot + Vec3::Y * 0.35, 3.7, 0.46, red);
        }
    }
    for wall in Wall::of_box([-5.5, 5.5], [-5.5, 5.5]) {
        for (low, high, out, color) in [
            (4.9, 5.3, 0.25, green),
            (5.3, 5.55, 0.32, gold),
            (5.55, 6.0, 0.28, blue),
        ] {
            wall.slab(
                &mut kit,
                [-0.3, wall.long + 0.3],
                [low, high],
                [-0.5, out],
                color,
            );
        }
        // Brackets that carry the eaves, in turn of three colours.
        for index in 0..15_u8 {
            let at = f32::from(index) * wall.long / 14.0;
            let color = [green, red, blue][usize::from(index % 3)];
            for (step, out) in [(0.0, 0.7), (0.26, 1.15), (0.52, 1.6)] {
                wall.slab(
                    &mut kit,
                    [at - 0.1, at + 0.1],
                    [6.0 + step, 6.24 + step],
                    [-0.3, out],
                    color,
                );
            }
        }
    }
    kit.slab([-7.3, 7.3], [6.76, 6.9], [-7.3, 7.3], red);
    for (wide, low, high, top) in [
        (16.6, 6.9, 7.5, 0.84),
        (14.0, 7.5, 8.6, 0.74),
        (10.4, 8.6, 10.4, 0.55),
        (5.7, 10.4, 12.4, 0.1),
    ] {
        kit.prism(4, Vec3::new(0.0, low, 0.0), wide, high - low, top, tile);
    }
    kit.around(Vec3::ZERO, 4, |_, kit| {
        // A ridge down to each corner, its end turned up.
        let corner = |out: f32, up: f32| Vec3::new(-out, up, -out);
        for (from, to) in [
            (corner(0.5, 12.3), corner(2.9, 10.5)),
            (corner(2.9, 10.5), corner(5.2, 8.7)),
            (corner(5.2, 8.7), corner(7.0, 7.6)),
            (corner(7.0, 7.6), corner(8.6, 7.9)),
        ] {
            kit.add(Piece::bar(from, to, 0.32, tile));
        }
        for row in 0..13_u8 {
            let x = -7.2 + f32::from(row) * 1.2;
            kit.add(Piece::bar(
                Vec3::new(x, 7.25, -8.1),
                Vec3::new(x * 0.72, 8.75, -5.1),
                0.16,
                tile,
            ));
        }
    });
    kit.prism(8, Vec3::new(0.0, 12.2, 0.0), 0.9, 1.3, 0.3, gold);
    // The bell, a little over the floor, and the log that strikes it.
    kit.prism(24, Vec3::new(0.0, 1.55, 0.0), 2.3, 2.5, 0.84, bronze);
    kit.dome(Vec3::new(0.0, 4.05, 0.0), 1.95, 0.5, bronze);
    for (up, wide) in [(1.7, 2.36), (3.7, 2.08)] {
        kit.prism(24, Vec3::new(0.0, up, 0.0), wide, 0.16, 1.0, gold);
    }
    kit.post(Vec3::new(0.0, 4.5, 0.0), 1.2, 0.2, bronze);
    let log = [Vec3::new(1.5, 2.3, 0.0), Vec3::new(4.0, 2.3, 0.0)];
    kit.add(Piece::bar(log[0], log[1], 0.3, paint([130, 92, 60])));
    for x in [2.0, 3.5] {
        kit.slab([x - 0.02, x + 0.02], [2.4, 5.2], [-0.02, 0.02], bronze);
    }
    kit.finish("bell of friendship")
}

/// The round house at the end of the pier of Manhattan Beach: eight sides, a tiled roof and a
/// small lantern on it.
pub(crate) fn pier_round_house() -> LandmarkModel {
    let white = paint([240, 234, 220]);
    let tile = paint([184, 92, 60]);
    let blue = paint([56, 104, 142]);
    let mut kit = Kit::default();
    kit.prism(8, Vec3::new(0.0, -0.3, 0.0), 14.2, 6.6, 1.0, white);
    kit.prism(8, Vec3::new(0.0, 0.0, 0.0), 14.5, 0.9, 1.0, blue);
    let pane = Opening {
        wide: 1.5,
        high: 1.6,
        arched: true,
        frame: blue,
        lit: true,
    };
    kit.around(Vec3::ZERO, 8, |index, kit| {
        let wall = Wall::new([-2.9, -7.1], [2.9, -7.1]);
        wall.openings(kit, [0.3, 5.5], 4.0, 2, &pane);
        if index % 4 == 0 {
            let door = Opening {
                wide: 1.9,
                high: 2.3,
                arched: false,
                ..pane
            };
            wall.opening(kit, 2.9, 0.0, &door);
        } else {
            wall.openings(kit, [0.3, 5.5], 1.2, 2, &pane);
        }
    });
    kit.prism(8, Vec3::new(0.0, 6.3, 0.0), 16.0, 3.4, 0.3, tile);
    kit.prism(8, Vec3::new(0.0, 9.7, 0.0), 4.4, 1.9, 1.0, white);
    kit.around(Vec3::new(0.0, 9.7, 0.0), 8, |_, kit| {
        kit.slab([-0.55, 0.55], [0.5, 1.5], [-2.26, -2.1], blue);
    });
    kit.prism(8, Vec3::new(0.0, 11.6, 0.0), 5.4, 2.0, 0.05, tile);
    kit.post(Vec3::new(0.0, 13.4, 0.0), 2.6, 0.12, blue);
    kit.finish("round house on a pier")
}

/// The name of Venice in lights, on cables from one side of a street to the other.
pub(crate) fn venice_sign() -> LandmarkModel {
    const SPAN_M: f32 = 9.6;
    const HIGH_M: f32 = 8.6;
    let dark = paint([40, 42, 46]);
    let white = paint([246, 240, 220]);
    let red = paint([178, 44, 38]);
    let mut kit = Kit::default();
    for side in [-1.0_f32, 1.0] {
        let foot = Vec3::new(side * SPAN_M, -0.6, 0.0);
        kit.post(foot, HIGH_M + 2.4, 0.24, dark);
        kit.post(foot, 1.1, 0.5, dark);
        kit.dome(foot + Vec3::Y * (HIGH_M + 2.4), 0.4, 0.3, dark);
    }
    // Two cables that sag, and wires from the upper to the lower one.
    let sag = |x: f32, up: f32, deep: f32| {
        let share = x / SPAN_M;
        Vec3::new(x, up - deep * (1.0 - share * share), 0.0)
    };
    const LENGTHS: u8 = 16;
    for index in 0..LENGTHS {
        let at = |index: u8| (f32::from(index) / f32::from(LENGTHS) * 2.0 - 1.0) * SPAN_M;
        for (up, deep) in [(HIGH_M + 1.5, 0.75), (HIGH_M - 0.75, 0.1)] {
            let (from, to) = (sag(at(index), up, deep), sag(at(index + 1), up, deep));
            kit.add(Piece::bar(from, to, 0.035, dark));
        }
    }
    // Each letter on a dark back, seen from both ways, with a row of bulbs round it.
    for (index, letter) in ["V", "E", "N", "I", "C", "E"].into_iter().enumerate() {
        for turned in [0.0, PI] {
            let x = if turned == 0.0 {
                2.5 - index as f32
            } else {
                index as f32 - 2.5
            };
            let mut one = Kit::default();
            one.slab([-0.62, 0.62], [-0.75, 0.75], [-0.1, 0.0], red);
            let shapes = ow_assembly::lettering(letter, 1.15, 0.08, white);
            one.add_all(
                shapes.into_iter().map(|it| it.glowing([7.0, 5.8, 3.4])),
                Vec3::Z * -0.13,
                Quat::IDENTITY,
            );
            let by = Vec3::new(
                x * 1.7 * if turned == 0.0 { 1.0 } else { -1.0 },
                HIGH_M,
                0.0,
            );
            kit.add_all(one.into_pieces(), by, Quat::from_rotation_y(turned));
        }
    }
    kit.finish("sign over a street")
}

/// Half the width of the liner's hull at so much of its length from the bow, 0 to 1, at the deck.
fn beam(share: f32) -> f32 {
    let bow = (share / 0.34).clamp(0.0, 1.0);
    let stern = ((1.0 - share) / 0.2).clamp(0.0, 1.0);
    18.0 * (1.0 - (1.0 - bow).powf(1.9)) * (1.0 - 0.95 * (1.0 - stern).powf(3.2))
}

/// The liner of 1936 that lies at Long Beach: 310 m of black hull under white decks, with three
/// funnels and two masts.
pub(crate) fn liner() -> LandmarkModel {
    const LONG_M: f32 = 310.0;
    const LENGTHS: u8 = 62;
    let black = paint([26, 26, 30]);
    let red = paint([140, 42, 34]);
    let white = paint([240, 240, 234]);
    let orange = paint([206, 74, 40]);
    let glass = paint([52, 66, 78]);
    let wood = paint([168, 136, 98]);
    let brass = paint([196, 168, 96]);
    let mut kit = Kit::default();
    let warm = [2.6, 2.0, 1.1];
    for index in 0..LENGTHS {
        let step = LONG_M / f32::from(LENGTHS);
        let share = (f32::from(index) + 0.5) / f32::from(LENGTHS);
        let z = [
            (f32::from(index)) * step - LONG_M * 0.5,
            f32::from(index + 1) * step - LONG_M * 0.5,
        ];
        let half = beam(share).max(0.6);
        // The deck rises towards both ends.
        let sheer = 3.2 * ((0.3 - share) / 0.3).max(0.0).powi(2)
            + 1.2 * ((share - 0.75) / 0.25).max(0.0).powi(2);
        let deck = 13.0 + sheer;
        let under = half * (0.72 + 0.28 * (share / 0.25).min(1.0));
        kit.slab([-under, under], [-3.0, 1.3], z, red);
        kit.slab([-half, half], [1.3, deck], z, black);
        kit.slab([-half, half], [deck, deck + 0.1], z, wood);
        for side in [-1.0_f32, 1.0] {
            let edge = side * half;
            let wall = |out: f32| {
                let (a, b) = (edge, edge + side * out);
                [a.min(b), a.max(b)]
            };
            kit.slab(wall(-0.25), [deck, deck + 1.1], z, white);
            if (4..58).contains(&index) {
                // Two rows of portholes.
                for (row, up) in [6.0, 9.2].into_iter().enumerate() {
                    for hole in [0.27_f32, 0.73] {
                        let middle = z[0] + step * hole;
                        let pane = Piece::drum(
                            Vec3::new(edge, up + sheer * 0.6, middle),
                            Vec3::new(0.55, 0.16, 0.55),
                            1.0,
                            brass,
                        )
                        .turned(Quat::from_rotation_z(FRAC_PI_2));
                        let is_lit = (u16::from(index) * 7 + row as u16 * 3) % 5 < 3;
                        kit.add(if is_lit { pane.glowing(warm) } else { pane });
                    }
                }
            }
        }
    }
    // The white decks, each shorter than the one under it.
    for (row, (from, to, inset)) in [
        (-84.0, 112.0, 0.4),
        (-76.0, 100.0, 0.7),
        (-70.0, 88.0, 1.6),
        (-64.0, 74.0, 3.6),
    ]
    .into_iter()
    .enumerate()
    {
        let low = 13.0 + row as f32 * 3.0;
        let lengths = 14_u8;
        for index in 0..lengths {
            let step = (to - from) / f32::from(lengths);
            let z = [
                from + f32::from(index) * step,
                from + f32::from(index + 1) * step,
            ];
            let share = ((z[0] + z[1]) * 0.5 + LONG_M * 0.5) / LONG_M;
            let half = beam(share) - inset;
            kit.slab([-half, half], [low, low + 2.9], z, white);
            kit.slab([-half - 0.3, half + 0.3], [low + 2.8, low + 3.0], z, white);
            for side in [-1.0_f32, 1.0] {
                for pane in 0..3_u8 {
                    let long = step / 3.0;
                    let at = z[0] + (f32::from(pane) + 0.5) * long;
                    let x = [side * half - 0.06, side * half + 0.06];
                    let mut one = Kit::default();
                    one.slab(
                        x,
                        [low + 1.0, low + 2.3],
                        [at - long * 0.38, at + long * 0.38],
                        glass,
                    );
                    let is_lit = !(index * 5 + pane * 3 + row as u8).is_multiple_of(4);
                    for it in one.into_pieces() {
                        kit.add(if is_lit { it.glowing(warm) } else { it });
                    }
                }
            }
        }
    }
    // The bridge, with wings out to both sides.
    kit.slab([-12.0, 12.0], [25.0, 28.2], [-63.0, -52.0], white);
    kit.slab([-18.6, 18.6], [25.0, 27.0], [-62.0, -58.6], white);
    kit.slab([-11.6, 11.6], [26.4, 27.6], [-63.1, -62.9], glass);
    // Boats in their davits.
    for side in [-1.0_f32, 1.0] {
        for boat in 0..11_u8 {
            let at = Vec3::new(side * 16.6, 25.6, -48.0 + f32::from(boat) * 11.4);
            let hull = Piece::new(PieceShape::Dome, at, Vec3::new(3.2, 1.8, 9.2), white);
            kit.add(hull.turned(Quat::from_rotation_x(PI)));
            let cover = Vec3::new(3.0, 0.7, 8.8);
            let top = at + Vec3::Y * 1.2;
            kit.add(Piece::new(PieceShape::Dome, top, cover, orange));
            for end in [-3.4, 3.4] {
                let foot = at + Vec3::new(-side * 2.6, -1.0, end);
                let head = at + Vec3::new(0.0, 2.6, end);
                kit.add(Piece::bar(foot, head, 0.24, white));
            }
        }
    }
    // Funnels that lean back, each with two thin rings under its black top.
    let lean = Quat::from_rotation_x(0.17);
    for (z, high) in [(-34.0, 21.0), (6.0, 20.0), (44.0, 19.0)] {
        let foot = Vec3::new(0.0, 24.0, z);
        let tube = |low: f32, tall: f32, wide: f32, color: [f32; 4]| {
            let size = Vec3::new(7.4 * wide, tall, 10.4 * wide);
            Piece::drum(Vec3::Y * (low + tall * 0.5), size, 1.0, color).carried(foot, lean)
        };
        kit.add(tube(0.0, high - 4.0, 1.0, orange));
        kit.add(tube(high - 4.0, 4.0, 1.0, black));
        for up in [high * 0.35, high * 0.55] {
            kit.add(tube(up, 0.16, 1.015, black));
        }
        kit.slab([-5.4, 5.4], [24.0, 27.0], [z - 7.0, z + 7.0], white);
        for side in [-1.0_f32, 1.0] {
            let from = Vec3::new(side * 3.4, 22.0 + high, z + 3.4);
            let to = Vec3::new(side * 13.0, 25.0, z + 9.0);
            kit.add(Piece::bar(from, to, 0.07, black));
        }
    }
    for (z, high, foot) in [(-92.0, 44.0, 14.0), (78.0, 34.0, 22.0)] {
        let at = Vec3::new(0.0, foot, z);
        let mast = Piece::drum(
            Vec3::Y * (high * 0.5),
            Vec3::new(1.0, high, 1.0),
            0.4,
            brass,
        );
        kit.add(mast.carried(at, Quat::from_rotation_x(0.1)));
        for side in [-1.0_f32, 1.0] {
            let to = Vec3::new(side * 14.0, foot, z + 12.0);
            let from = at + Vec3::new(0.0, high * 0.85, high * 0.085);
            kit.add(Piece::bar(from, to, 0.07, black));
        }
    }
    // Hatches and winches on the foredeck, and an anchor on each bow.
    for z in [-104.0, -118.0] {
        kit.slab([-3.0, 3.0], [13.0, 15.0], [z - 3.0, z + 3.0], white);
    }
    for side in [-1.0_f32, 1.0] {
        let at = Vec3::new(side * (beam(0.05) + 0.25), 9.6, -139.0);
        kit.add(Piece::block(at, Vec3::new(0.5, 3.0, 0.5), brass));
        kit.add(Piece::block(
            at - Vec3::Y * 1.4,
            Vec3::new(0.5, 0.6, 2.6),
            brass,
        ));
    }
    kit.finish("liner")
}
