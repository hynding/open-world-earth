//! The pier: the sign over its entrance, the carousel building and the
//! drop tower. The coaster has a file of its own, and the big wheel is
//! open-world's.

use crate::carousel::{self, DECK_M, DECK_TOP_M, HOUSING_M};
use crate::kit::{Kit, Opening, Wall, paint};
use ow_assembly::{DropLeg, DropShape, DropTower, Piece, PieceShape, Ride, lettering};
use ow_destruction::Material;
use ow_math::{Quat, Vec3};
use ow_runtime::{LandmarkModel, Room, RoomLight};

/// How much higher the carousel building's roof is under the lantern than
/// at its walls, in metres.
const TENT_M: f32 = 4.3;
/// How strong each light of its hall is, in lumens.
const HALL_LUMENS: f32 = 14_000.0;
/// Where the band organ stands in the hall, by the building's own axes, in
/// metres.
const ORGAN_AT: Vec3 = Vec3::new(9.9, 0.0, 9.9);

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
    kit.finish_of("pier sign", Material::Steel)
}

/// The carousel building of 1916: a square hall two storeys high with an
/// eight-sided tower at each corner, under a tent roof that rises to a
/// lantern and an onion dome. A doorway in the middle of each side leads in
/// to the carousel.
pub(crate) fn hippodrome() -> LandmarkModel {
    const HALF_M: f32 = 14.2;
    const WALLS_M: f32 = 8.0;
    const TOWER_M: f32 = 4.8;
    /// How thick the walls are, in metres.
    const THICK_M: f32 = 0.35;
    /// How many bays there are to a side, and the one with the doorway.
    const BAYS: u8 = 7;
    const DOOR_BAY: u8 = 3;
    let cream = paint([236, 218, 178]);
    let trim = paint([250, 244, 228]);
    let teal = paint([54, 118, 128]);
    let maroon = paint([134, 48, 44]);
    let roof = paint([148, 142, 134]);
    let gold = paint([218, 172, 62]);
    let mut kit = Kit::default();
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
        // pair of arched windows over it. The middle arch is open.
        let bays = [TOWER_M * 0.55, wall.long - TOWER_M * 0.55];
        let bay = (bays[1] - bays[0]) / f32::from(BAYS);
        let door = wall.long * 0.5;
        let half = arch.wide * 0.5;
        let way = (door, arch.wide, arch.high + 0.35);
        wall.with_doorway(&mut kit, [0.0, WALLS_M], THICK_M, way, cream);
        let inner = wall.inside(THICK_M);
        for face in [wall, inner] {
            face.door_frame(&mut kit, 0.0, way, trim);
            for index in (0..BAYS).filter(|index| *index != DOOR_BAY) {
                let at = bays[0] + bay * (f32::from(index) + 0.5);
                face.opening(&mut kit, at, 0.35, &arch);
            }
            face.openings(&mut kit, bays, 5.1, 14, &above);
            for along in [[0.0, door - half], [door + half, wall.long]] {
                face.slab(&mut kit, along, [0.0, 0.3], [0.0, 0.1], maroon);
            }
            face.slab(&mut kit, [0.0, wall.long], [4.35, 4.65], [0.0, 0.18], teal);
        }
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
        for post in 0..=BAYS {
            let at = bays[0] + bay * f32::from(post);
            for face in [wall, inner] {
                face.slab(
                    &mut kit,
                    [at - 0.16, at + 0.16],
                    [0.3, WALLS_M - 0.4],
                    [0.0, 0.14],
                    trim,
                );
            }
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
        // One side of the tent roof, a plate that leans in to the lantern,
        // and the beams under it that meet over the middle.
        let (low, high) = (HALF_M - 0.3, 3.0);
        let slope = TENT_M.hypot(low - high);
        let middle = Vec3::new(0.0, WALLS_M + TENT_M * 0.5, -(low + high) * 0.5);
        let plate = Piece::new(
            PieceShape::Gable { ridge: high / low },
            Vec3::ZERO,
            Vec3::new(low * 2.0, slope, 0.2),
            roof,
        )
        .turned(Quat::from_rotation_x(((low - high) / TENT_M).atan()));
        kit.add_all(
            [plate.carried(middle, Quat::IDENTITY)],
            Vec3::ZERO,
            wall.turned(),
        );
        for beam in [-2.0_f32, -1.0, 0.0, 1.0, 2.0] {
            let at = |along: f32, up: f32, out: f32| {
                let mut one = Kit::default();
                wall.slab(&mut one, [along, along], [up, up], [out, out], trim);
                one.into_pieces()[0].center
            };
            kit.add(Piece::bar(
                at(door + beam * 5.0, WALLS_M - 0.7, -THICK_M),
                at(door + beam * 1.0, WALLS_M + TENT_M - 0.75, -(HALF_M - 2.7)),
                0.2,
                trim,
            ));
        }
    }
    inside(&mut kit);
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
    // The lantern on its curb, and the onion dome.
    kit.prism(4, Vec3::Y * (WALLS_M + TENT_M - 0.15), 6.5, 0.2, 1.0, trim);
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
    let floor = HALF_M - THICK_M;
    let model = kit.finish("carousel building");
    LandmarkModel {
        // A test holds that the carousel can turn.
        rides: carousel::carousel()
            .map(Ride::Carousel)
            .into_iter()
            .collect(),
        rooms: vec![Room {
            low: Vec3::new(-floor, 0.0, -floor),
            high: Vec3::new(floor, WALLS_M + TENT_M, floor),
            lights: [0.0_f32, 1.0, 2.0]
                .map(|third| {
                    let around = Quat::from_rotation_y(third * std::f32::consts::TAU / 3.0);
                    RoomLight {
                        at: around.rotate(Vec3::X * 9.6) + Vec3::Y * 6.2,
                        lumens: HALL_LUMENS,
                        reach_m: 26.0,
                    }
                })
                .to_vec(),
        }],
        ..model
    }
}

/// What stands still in the hall: the floor, the foot of the deck, the
/// housing round the works in the middle, the rail round it all, the band
/// organ and the benches.
fn inside(kit: &mut Kit) {
    /// How far the rail is from the middle, in metres, and how many lengths
    /// it is made of; every fourth is left out to get in by.
    const RAIL_M: f32 = 9.2;
    const LENGTHS: u8 = 24;
    let maple = paint([190, 146, 96]);
    let dark = paint([84, 58, 40]);
    let red = paint([158, 34, 40]);
    let gold = paint([222, 176, 70]);
    let cream = paint([242, 228, 196]);
    let blue = paint([36, 92, 142]);
    let green = paint([32, 98, 78]);
    kit.slab([-13.85, 13.85], [0.0, 0.03], [-13.85, 13.85], maple);
    // The deck that turns lies just over this one, which is stood on.
    let wide = DECK_M * 2.0 - 0.1;
    kit.prism(32, Vec3::ZERO, wide, DECK_TOP_M - 0.03, 1.0, dark);
    // The housing, with a painted panel or a glass on each of its sides.
    let across = HOUSING_M * 2.0 - 0.1;
    kit.prism(12, Vec3::ZERO, across, 4.6, 1.0, cream);
    kit.prism(12, Vec3::Y * 0.3, across + 0.12, 0.35, 1.0, red);
    kit.prism(12, Vec3::Y * 3.5, across + 0.14, 0.3, 1.0, gold);
    for side in 0..12_u8 {
        let turned = Quat::from_rotation_y(f32::from(side) * std::f32::consts::FRAC_PI_6);
        let out = HOUSING_M - 0.05;
        let glass = if side % 2 == 0 {
            blue
        } else {
            paint([190, 208, 216])
        };
        let mut one = Kit::default();
        one.slab([-0.62, 0.62], [0.85, 3.3], [-out - 0.04, -out + 0.1], gold);
        one.slab([-0.52, 0.52], [0.95, 3.2], [-out - 0.06, -out + 0.1], glass);
        kit.add_all(one.into_pieces(), Vec3::ZERO, turned);
    }
    // The rail, open towards each doorway.
    for length in (0..LENGTHS).filter(|length| length % 6 != 0) {
        let step = std::f32::consts::TAU / f32::from(LENGTHS);
        let at = |edge: f32| {
            let around = Quat::from_rotation_y((f32::from(length) + edge) * step);
            around.rotate(-Vec3::Z * RAIL_M)
        };
        let (from, to) = (at(-0.5), at(0.5));
        for up in [0.5, 0.98] {
            kit.add(Piece::bar(
                from + Vec3::Y * up,
                to + Vec3::Y * up,
                0.07,
                gold,
            ));
        }
        for end in [from, to] {
            kit.post(end, 1.05, 0.09, red);
        }
    }
    // The band organ, in the corner on the right at the back.
    let mut organ = Kit::default();
    organ.slab([-2.0, 2.0], [0.0, 1.1], [-0.6, 0.6], green);
    organ.slab([-2.1, 2.1], [1.1, 1.25], [-0.7, 0.65], gold);
    organ.slab([-1.9, 1.9], [1.25, 3.1], [0.0, 0.6], cream);
    organ.slab([-2.1, 2.1], [3.1, 3.35], [-0.25, 0.65], gold);
    organ.shape(
        PieceShape::Gable { ridge: 0.2 },
        [-1.6, 1.6],
        [3.35, 4.0],
        [0.0, 0.5],
        red,
    );
    for pipe in 0..15_u8 {
        let aside = (f32::from(pipe) - 7.0) * 0.24;
        let high = 1.65 - aside.abs() * 0.45;
        organ.post(Vec3::new(aside, 1.25, -0.12), high, 0.15, gold);
    }
    for side in [-1.75, 1.75] {
        // A drum on each side of the pipes.
        organ.add(
            Piece::drum(
                Vec3::new(side, 1.75, -0.35),
                Vec3::new(0.7, 0.3, 0.7),
                1.0,
                red,
            )
            .turned(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        );
    }
    let corner = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_4);
    kit.add_all(organ.into_pieces(), ORGAN_AT, corner);
    // Benches along the walls, clear of the doorways.
    for quarter in 0..4_u8 {
        let turned = Quat::from_rotation_y(f32::from(quarter) * std::f32::consts::FRAC_PI_2);
        let mut one = Kit::default();
        for middle in [-5.0_f32, 5.0] {
            let x = [middle - 1.3, middle + 1.3];
            one.slab(x, [0.4, 0.47], [-13.6, -13.1], dark);
            one.slab(x, [0.6, 0.95], [-13.65, -13.58], dark);
            for leg in x {
                one.slab(
                    [leg - 0.05, leg + 0.05],
                    [0.0, 0.95],
                    [-13.65, -13.1],
                    green,
                );
            }
        }
        kit.add_all(one.into_pieces(), Vec3::ZERO, turned);
    }
}

/// How high the mast of the drop tower is, in metres.
const DROP_MAST_M: f32 = 20.6;
/// How high its seats are over the deck when they stand, in metres.
const DROP_SEAT_M: f32 = 0.86;
/// Where the seats of a side are along it, in metres.
const DROP_SEATS_M: [f32; 3] = [-0.6, 0.0, 0.6];
/// How far out from the mast one gets on, in metres.
const DROP_DOOR_M: f32 = 2.35;
/// The way its line of people stands, from its end to the seats, in metres:
/// round the end of the railing that the pier has nine metres before it.
const DROP_WAY: [[f32; 3]; 4] = [
    [5.6, 0.0, -14.0],
    [5.6, 0.0, -8.0],
    [0.0, 0.0, -5.0],
    [0.0, 0.0, -DROP_DOOR_M],
];
/// How long the seats stand between two rides, in seconds.
const DROP_STANDS_S: f32 = 28.0;

/// What the seats of the drop tower do in one ride: slowly up, a while to look
/// out over the bay, and down in bounds.
fn drop_legs() -> Vec<DropLeg> {
    let up = |to_m: f32, most_m_s: f32, waits_s: f32| DropLeg {
        to_m,
        gathers_m_s2: 3.0,
        most_m_s,
        brakes_m_s2: 3.0,
        waits_s,
    };
    // Nearly as quick as a stone.
    let down = |to_m: f32| DropLeg {
        to_m,
        gathers_m_s2: 9.3,
        most_m_s: 14.0,
        brakes_m_s2: 14.0,
        waits_s: 0.2,
    };
    vec![
        up(16.8, 2.2, 4.0),
        down(6.0),
        up(11.5, 6.0, 0.6),
        down(3.0),
        up(7.0, 5.0, 0.4),
        down(1.2),
        up(0.0, 0.6, 0.0),
    ]
}

/// One side of the ring of seats: three of them looking out, along -Z.
fn drop_side() -> Vec<Piece> {
    let steel = paint([210, 212, 216]);
    let blue = paint([30, 128, 190]);
    let yellow = paint([242, 186, 40]);
    let dark = paint([40, 42, 46]);
    let mut kit = Kit::default();
    // What runs on the mast, and the arms to the back rests.
    kit.slab([-0.55, 0.55], [0.55, 2.0], [-0.86, -0.8], steel);
    for x in [-0.45, 0.45] {
        kit.slab([x - 0.05, x + 0.05], [0.7, 0.8], [-1.0, -0.86], steel);
        kit.slab([x - 0.05, x + 0.05], [1.6, 1.7], [-1.0, -0.86], steel);
    }
    kit.slab([-0.93, 0.93], [0.6, 2.1], [-1.1, -1.0], blue);
    kit.slab(
        [-0.93, 0.93],
        [DROP_SEAT_M - 0.12, DROP_SEAT_M],
        [-1.58, -1.1],
        blue,
    );
    for x in DROP_SEATS_M {
        kit.slab([x - 0.2, x + 0.2], [1.75, 2.05], [-1.14, -1.1], dark);
    }
    for x in [-0.93, -0.3, 0.3, 0.93] {
        kit.slab(
            [x - 0.03, x + 0.03],
            [DROP_SEAT_M, DROP_SEAT_M + 0.3],
            [-1.5, -1.1],
            yellow,
        );
    }
    let lamp = Piece::block(Vec3::new(0.0, 2.14, -1.05), Vec3::splat(0.1), yellow);
    kit.add(lamp.lit());
    kit.into_pieces()
}

/// The drop tower beside the wheel: a lattice mast, and a ring of seats that
/// goes up it.
pub(crate) fn drop_tower() -> LandmarkModel {
    let steel = paint([232, 234, 236]);
    let blue = paint([30, 128, 190]);
    let yellow = paint([242, 186, 40]);
    let mut kit = Kit::default();
    kit.slab([-1.9, 1.9], [0.0, 0.35], [-1.9, 1.9], paint([120, 98, 74]));
    let half = 0.6;
    let corners = [[-half, -half], [half, -half], [half, half], [-half, half]];
    let bays = 12_u8;
    let bay = DROP_MAST_M / f32::from(bays);
    for (index, a) in corners.iter().enumerate() {
        let b = corners[(index + 1) % corners.len()];
        let at = |corner: [f32; 2], up: f32| Vec3::new(corner[0], up, corner[1]);
        kit.add(Piece::bar(at(*a, 0.0), at(*a, DROP_MAST_M), 0.18, steel));
        for level in 0..bays {
            let up = f32::from(level) * bay;
            let (from, to) = if level % 2 == 0 { (*a, b) } else { (b, *a) };
            kit.add(Piece::bar(at(from, up), at(to, up + bay), 0.09, steel));
            kit.add(Piece::bar(at(*a, up + bay), at(b, up + bay), 0.09, steel));
        }
    }
    kit.prism(8, Vec3::Y * DROP_MAST_M, 2.4, 0.5, 1.0, blue);
    kit.prism(8, Vec3::Y * (DROP_MAST_M + 0.5), 2.0, 0.8, 0.0, yellow);
    for level in 1..bays {
        let up = f32::from(level) * bay;
        for corner in corners {
            let at = Vec3::new(corner[0] * 1.22, up, corner[1] * 1.22);
            kit.add(Piece::block(at, Vec3::splat(0.14), yellow).lit());
        }
    }
    let ride = DropTower::new(DropShape {
        middle: Vec3::ZERO,
        sides: 4,
        side: drop_side(),
        // Against the back rest, with their feet over the deck.
        seats: DROP_SEATS_M
            .map(|x| Vec3::new(x, DROP_SEAT_M - 0.43, -1.27))
            .to_vec(),
        door: Vec3::Z * -DROP_DOOR_M,
        legs: drop_legs(),
        stands_s: DROP_STANDS_S,
        way: DROP_WAY.iter().map(|at| Vec3::from_array(*at)).collect(),
    });
    LandmarkModel {
        // A test holds that these legs make a ride.
        rides: ride.map(Ride::Drop).into_iter().collect(),
        ..kit.finish_of("drop tower", Material::Steel)
    }
}

#[cfg(test)]
mod drop_tests {
    use super::*;

    #[test]
    fn the_seats_go_up_the_mast_and_fall() {
        let model = drop_tower();
        let [Ride::Drop(tower)] = &model.rides[..] else {
            panic!("the drop tower has no ride");
        };
        let steps = (tower.lap_s() * 10.0) as u16;
        let up = |step: u16| tower.height_m(tower.gone_m(f64::from(step) * 0.1));
        let highest = (0..steps).map(up).fold(0.0, f32::max);
        // The top of the back rests stays under that of the mast.
        assert!((16.0..DROP_MAST_M - 2.2).contains(&highest), "{highest}");
        let falls = (1..steps).map(|step| (up(step - 1) - up(step)) * 10.0);
        let fastest = falls.fold(0.0, f32::max);
        assert!((9.0..14.0).contains(&fastest), "{fastest}");
        assert!((50.0..80.0).contains(&tower.lap_s()), "{}", tower.lap_s());
    }
}
