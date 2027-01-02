//! City Hall and the clock tower by the Promenade.

use crate::kit::{Hollow, Kit, Opening, Wall, paint};
use ow_assembly::{Piece, PieceShape, lettering};
use ow_math::{Quat, Vec3};
use ow_runtime::{Flag, FlagKind, LandmarkModel, RoomLight};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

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
    // The front, and a wing back from each end of it. The front's own wall
    // stops at the middle, which stands before it.
    let (mid, front) = (11.0, -27.4);
    for (x, z) in [
        ([-36.0, 36.0], [-26.0, -4.4]),
        ([-36.0, -18.3], [-4.4, 26.6]),
        ([16.8, 32.0], [-4.4, 15.4]),
    ] {
        kit.slab_round(x, [DOWN_M, WINGS_M], z, &LOBBY, pale);
        let mut walls = Wall::of_box(x, z);
        if x[0] < -mid && x[1] > mid {
            let halves = [
                Wall::new([x[0], z[0]], [-mid, z[0]]),
                Wall::new([mid, z[0]], [x[1], z[0]]),
            ];
            walls.splice(..1, halves);
        }
        for wall in walls {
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
    kit.slab_round([-mid, mid], [DOWN_M, 13.2], [front, -6.0], &LOBBY, pale);
    kit.slab(
        [-mid - 0.2, mid + 0.2],
        [12.9, 13.3],
        [front - 0.2, -5.8],
        stone,
    );
    let block = [-7.4, 7.4];
    kit.slab_round(block, [DOWN_M, 14.6], [LOBBY.z[0], -9.0], &LOBBY, pale);
    let doorway = Hollow {
        x: [-DOORWAY_M, DOORWAY_M],
        y: [0.0, 3.9],
        z: [front - 2.0, 0.0],
    };
    kit.slab_round(
        block,
        [DOWN_M, 14.6],
        [front - 0.8, LOBBY.z[0]],
        &doorway,
        pale,
    );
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
    // The doorway: bands of tile stepping in to bronze doors, which stand
    // open.
    for (half, high, out, color) in [
        (3.6, 5.6, 0.12, blue),
        (3.15, 5.2, 0.2, yellow),
        (2.85, 4.9, 0.28, terracotta),
        (2.55, 4.6, 0.36, blue),
        (2.2, 4.2, 0.42, bronze),
    ] {
        for side in [[-half, -DOORWAY_M], [DOORWAY_M, half]] {
            let along = side.map(|at| middle + at);
            face.slab(&mut kit, along, [0.0, high], [0.0, out], color);
        }
        let along = [middle - half, middle + half];
        face.slab(&mut kit, along, [doorway.y[1], high], [0.0, out], color);
    }
    for side in [-1.0, 1.0] {
        let hinge = side * (DOORWAY_M - 0.04);
        kit.slab(
            [hinge - 0.04, hinge + 0.04],
            [0.05, 3.6],
            [LOBBY.z[0] + 0.05, LOBBY.z[0] + 1.75],
            bronze,
        );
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
    let lights = lobby(&mut kit);
    LandmarkModel {
        rooms: vec![LOBBY.room(lights)],
        flags: vec![Flag {
            at: tower + Vec3::Y * 29.9,
            long_m: 2.4,
            high_m: 1.5,
            kind: FlagKind::Country,
        }],
        ..kit.finish("city hall")
    }
}

/// Half the width of City Hall's doorway, in metres.
const DOORWAY_M: f32 = 1.95;
/// The space of City Hall's lobby, in metres. It reaches from just behind
/// the front wall to under the tower.
const LOBBY: Hollow = Hollow {
    x: [-6.8, 6.8],
    y: [0.0, 5.7],
    z: [-27.75, -10.6],
};

/// City Hall's lobby: a floor of polished stone in a pattern of squares, a
/// high band of tile, a mural of the hills and one of the bay, lamps on
/// rods and a desk at the far end. The murals are our own and are not
/// drawn after those in the real one. Returns its lights.
fn lobby(kit: &mut Kit) -> Vec<RoomLight> {
    /// How high the tile goes up the walls, in metres.
    const TILE_M: f32 = 1.7;
    /// How far apart the squares of the floor are, in metres.
    const SQUARE_M: f32 = 1.7;
    let plaster = paint([240, 230, 206]);
    let sand = paint([214, 194, 156]);
    let dark = paint([92, 62, 48]);
    let blue = paint([26, 88, 150]);
    let yellow = paint([236, 178, 44]);
    let terracotta = paint([188, 84, 48]);
    let bronze = paint([92, 76, 54]);
    let wood = paint([116, 72, 42]);
    let (x, y, z) = (LOBBY.x, LOBBY.y, LOBBY.z);
    // The floor: squares set cornerwise, with a border.
    kit.slab(x, [0.0, 0.02], z, sand);
    for column in 0..7_u8 {
        for row in 0..9_u8 {
            let at = Vec3::new(
                (f32::from(column) - 3.0) * SQUARE_M,
                0.02,
                z[0] + 1.75 + f32::from(row) * SQUARE_M,
            );
            let color = if (row + column) % 2 == 0 {
                terracotta
            } else {
                dark
            };
            let square = Piece::block(Vec3::ZERO, Vec3::new(0.62, 0.02, 0.62), color);
            kit.add(square.carried(at, Quat::from_rotation_y(FRAC_PI_4)));
        }
    }
    let walls = LOBBY.walls();
    for (index, wall) in walls.iter().enumerate() {
        // The front wall has the doorway in its middle.
        let half = wall.long * 0.5;
        let lengths = if index == 0 {
            vec![[0.0, half - DOORWAY_M], [half + DOORWAY_M, wall.long]]
        } else {
            vec![[0.0, wall.long]]
        };
        for along in lengths {
            for (up, out, color) in [
                ([0.0, 0.16], 0.06, dark),
                ([0.16, TILE_M], 0.03, blue),
                ([TILE_M - 0.42, TILE_M - 0.32], 0.045, yellow),
                ([TILE_M, TILE_M + 0.1], 0.07, terracotta),
            ] {
                wall.slab(kit, along, up, [0.0, out], color);
            }
            // Small tiles set cornerwise in the band.
            let count = ((along[1] - along[0]) / 0.6) as u16;
            let step = (along[1] - along[0]) / f32::from(count.max(1));
            for tile in 0..count {
                let at = along[0] + step * (f32::from(tile) + 0.5);
                let color = if tile % 2 == 0 { terracotta } else { yellow };
                let up = [TILE_M - 0.24, TILE_M - 0.08];
                wall.slab(kit, [at - 0.08, at + 0.08], up, [0.0, 0.045], color);
            }
        }
        let long = [0.0, wall.long];
        wall.slab(kit, long, [y[1] - 0.35, y[1]], [0.0, 0.16], plaster);
        wall.slab(kit, long, [y[1] - 0.42, y[1] - 0.35], [0.0, 0.1], yellow);
    }
    hills(kit, &walls[1]);
    bay(kit, &walls[3]);
    // Doors to the offices, shut, on both sides of the desk.
    for side in [-1.0, 1.0] {
        let at = walls[2].long * 0.5 + side * 4.7;
        walls[2].slab(
            kit,
            [at - 0.75, at + 0.75],
            [0.0, 2.55],
            [0.0, 0.08],
            bronze,
        );
        for leaf in [-0.34, 0.34] {
            let along = [at + leaf - 0.3, at + leaf + 0.3];
            walls[2].slab(kit, along, [0.06, 2.4], [0.0, 0.12], wood);
        }
    }
    kit.add_all(
        lettering("INFORMATION", 0.4, 0.06, bronze),
        Vec3::new(0.0, 3.3, z[1] - 0.03),
        Quat::IDENTITY,
    );
    // The desk, with its ends turned back.
    let desk = z[1] - 2.6;
    for (x, z) in [
        ([-2.1, 2.1], [desk, desk + 0.55]),
        ([-2.1, -1.55], [desk + 0.55, desk + 1.4]),
        ([1.55, 2.1], [desk + 0.55, desk + 1.4]),
    ] {
        kit.slab(x, [0.0, 1.0], z, wood);
        kit.slab(
            [x[0] - 0.05, x[1] + 0.05],
            [1.0, 1.06],
            [z[0] - 0.05, z[1] + 0.05],
            dark,
        );
    }
    kit.slab([-1.9, 1.9], [0.3, 0.7], [desk - 0.03, desk], yellow);
    kit.slab([-1.8, 1.8], [0.38, 0.62], [desk - 0.05, desk], blue);
    // Benches along both sides.
    for side in [-1.0_f32, 1.0] {
        for along in [z[0] + 5.0, z[0] + 9.6] {
            let seat = [side * 6.3 - 0.3, side * 6.3 + 0.3];
            kit.slab(seat, [0.38, 0.46], [along - 1.1, along + 1.1], wood);
            for end in [-0.95, 0.95] {
                kit.slab(
                    [seat[0] + 0.05, seat[1] - 0.05],
                    [0.0, 0.38],
                    [along + end - 0.08, along + end + 0.08],
                    bronze,
                );
            }
        }
    }
    // Lamps on rods: a bronze ring round a bright drum.
    let lamps = [z[0] + 4.2, z[0] + 12.0].map(|along| Vec3::new(0.0, y[1] - 1.5, along));
    for at in lamps {
        kit.post(at + Vec3::Y * 0.4, 1.1, 0.05, bronze);
        kit.add(Piece::drum(at, Vec3::new(0.9, 0.5, 0.9), 1.0, plaster).glowing(LAMP_LIGHT));
        for up in [-0.27, 0.27] {
            kit.add(Piece::drum(
                at + Vec3::Y * up,
                Vec3::new(1.0, 0.08, 1.0),
                1.0,
                bronze,
            ));
        }
    }
    lamps
        .map(|at| RoomLight {
            at: at - Vec3::Y * 0.5,
            lumens: 7_000.0,
            reach_m: 16.0,
        })
        .to_vec()
}

/// The light of a lamp in City Hall's lobby, in candela per square metre.
const LAMP_LIGHT: [f32; 3] = [4.6, 3.9, 2.7];
/// Where the murals start up the wall and end, in metres.
const MURAL_M: [f32; 2] = [2.0, 5.1];

/// Fills a mural under a line: `line` gives how high it is, from 0 at the
/// foot of the mural to 1 at its top, for a share of the way along.
fn under(kit: &mut Kit, wall: &Wall, out: f32, color: [f32; 4], line: impl Fn(f32) -> f32) {
    /// How many strips a line is made of.
    const STRIPS: u8 = 96;
    let ends = [0.5, wall.long - 0.5];
    let step = (ends[1] - ends[0]) / f32::from(STRIPS);
    for strip in 0..STRIPS {
        let high = line((f32::from(strip) + 0.5) / f32::from(STRIPS));
        let from = ends[0] + step * f32::from(strip);
        let up = [
            MURAL_M[0],
            MURAL_M[0] + (MURAL_M[1] - MURAL_M[0]) * high.clamp(0.02, 1.0),
        ];
        wall.slab(kit, [from, from + step], up, [0.0, out], color);
    }
}

/// The frame of a mural, and its sky.
fn mural(kit: &mut Kit, wall: &Wall, sky: [f32; 4]) {
    let ends = [0.5, wall.long - 0.5];
    let frame = paint([92, 76, 54]);
    wall.slab(kit, ends, MURAL_M, [0.0, 0.02], sky);
    for up in [MURAL_M[0] - 0.08, MURAL_M[1]] {
        let along = [ends[0] - 0.08, ends[1] + 0.08];
        wall.slab(kit, along, [up, up + 0.08], [0.0, 0.14], frame);
    }
    for at in [ends[0] - 0.08, ends[1]] {
        wall.slab(kit, [at, at + 0.08], MURAL_M, [0.0, 0.14], frame);
    }
}

/// A mural of the mountains at sunrise, in flat shapes.
fn hills(kit: &mut Kit, wall: &Wall) {
    mural(kit, wall, paint([246, 208, 150]));
    let sun = (wall.long * 0.68, 3.95);
    for (across, out, color) in [
        (2.1, 0.03, [250, 224, 168]),
        (1.5, 0.036, [246, 186, 84]),
        (1.0, 0.042, [232, 122, 52]),
    ] {
        wall.disc(kit, sun, across, out, paint(color));
    }
    for (out, color, high, sway, waves, from) in [
        (0.052, [176, 132, 150], 0.56, 0.16, 7.0, 0.4),
        (0.064, [128, 96, 124], 0.44, 0.13, 10.0, 2.1),
        (0.076, [84, 104, 92], 0.32, 0.10, 8.0, 4.0),
        (0.088, [58, 82, 58], 0.18, 0.07, 13.0, 1.0),
    ] {
        under(kit, wall, out, paint(color), |share| {
            let turn = share * waves + from;
            high + sway * (turn.sin() * 0.7 + (turn * 2.3).sin() * 0.3)
        });
    }
}

/// A mural of the bay with sails on it, in flat shapes.
fn bay(kit: &mut Kit, wall: &Wall) {
    mural(kit, wall, paint([168, 210, 226]));
    for (at, up, across) in [(0.24, 4.5, 0.9), (0.28, 4.4, 0.7), (0.72, 4.7, 0.8)] {
        let cloud = paint([244, 240, 228]);
        wall.disc(kit, (wall.long * at, up), across, 0.03, cloud);
    }
    for (row, (out, color, high)) in [
        (0.04, [70, 150, 172], 0.50),
        (0.056, [44, 118, 152], 0.38),
        (0.072, [30, 88, 126], 0.25),
        (0.088, [226, 204, 158], 0.10),
    ]
    .into_iter()
    .enumerate()
    {
        let from = row as f32 * 1.3;
        under(kit, wall, out, paint(color), |share| {
            high + 0.025 * (share * 40.0 + from).sin()
        });
    }
    for (at, up, tall, color) in [
        (0.2, 3.35, 1.0, [246, 240, 224]),
        (0.45, 3.1, 1.3, [214, 92, 52]),
        (0.62, 3.4, 0.8, [246, 240, 224]),
        (0.82, 3.05, 1.2, [238, 184, 62]),
    ] {
        let at = wall.long * at;
        let sail = PieceShape::Prism { sides: 3, top: 0.0 };
        let half = tall * 0.32;
        wall.shape(
            kit,
            sail,
            [at - half, at + half],
            [up, up + tall],
            [0.05, 0.1],
            paint(color),
        );
        wall.slab(
            kit,
            [at - half, at + half],
            [up - 0.12, up - 0.04],
            [0.05, 0.1],
            paint([92, 62, 48]),
        );
    }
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
