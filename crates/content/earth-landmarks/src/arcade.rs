//! The games on the pier: a row of stalls where things are thrown for
//! prizes, and across from them a hall full of machines. What stands in them
//! and how they are played is open-world's; which there are and where is
//! ours.

use crate::kit::{Kit, Opening, Wall, paint};
use ow_assembly::{Piece, lettering};
use ow_destruction::Material;
use ow_math::{Quat, Vec3};
use ow_runtime::{GameSpot, GameStand, LandmarkModel, PierGameKind, Room, RoomLight};
use std::f32::consts::{FRAC_PI_2, PI};

/// Half the length and half the depth of the arcade outside, how thick its
/// walls are and how high to the ceiling and to the top of the parapet, in
/// metres. The first two are the map's, of the three buildings there.
const HALF_M: [f32; 2] = [12.95, 3.62];
const THICK_M: f32 = 0.25;
/// How thick the painted boards on its walls are indoors, in metres.
const BOARDS_M: f32 = 0.04;
/// How far these end from the edge of a doorway, in metres.
const BOARDS_BACK_M: f32 = 0.08;
const CEILING_M: f32 = 4.2;
const TOP_M: f32 = 5.3;
/// How wide its doorways are and how high to where their arches spring, in
/// metres.
const DOOR_M: (f32, f32) = (2.4, 1.6);
/// How strong each light of the hall is, in lumens, and where they are along
/// it, in metres. It is dim, so that the machines are seen to shine.
const HALL_LUMENS: f32 = 3_200.0;
const LIGHTS_AT_M: [f32; 4] = [-9.6, -3.2, 3.2, 9.6];
/// What the bulbs, the signs and the tubes of the hall shine with, in candela
/// per square metre.
const BULB_LIGHT: [f32; 3] = [900.0, 620.0, 300.0];
const SIGN_LIGHT: [f32; 3] = [210.0, 24.0, 90.0];
const TUBE_LIGHTS: [[f32; 3]; 2] = [[20.0, 120.0, 190.0], [190.0, 22.0, 120.0]];
/// How far a machine is kept off the wall behind it, in metres.
const OFF_WALL_M: f32 = 0.06;
/// How far the counter for prizes goes back from its front, in metres.
const COUNTER_BACK_M: f32 = 2.42;

/// The machines along the back wall and along the front one: what each is,
/// where it is along the hall, and how far it goes back from its front, in
/// metres.
const AT_THE_BACK: [(PierGameKind, f32, f32); 13] = [
    (PierGameKind::Claw, -11.9, 0.96),
    (PierGameKind::Claw, -10.7, 0.96),
    (PierGameKind::Claw, -9.5, 0.96),
    (PierGameKind::Roller, -7.9, 3.04),
    (PierGameKind::Roller, -6.8, 3.04),
    (PierGameKind::Roller, -5.7, 3.04),
    (PierGameKind::Roller, -4.6, 3.04),
    (PierGameKind::Gophers, -2.9, 1.06),
    (PierGameKind::Gophers, -1.6, 1.06),
    (PierGameKind::Gophers, -0.3, 1.06),
    (PierGameKind::Worm, 1.4, 0.75),
    (PierGameKind::Bricks, 2.6, 0.75),
    (PierGameKind::Worm, 3.8, 0.75),
];
const AT_THE_FRONT: [(PierGameKind, f32, f32); 6] = [
    (PierGameKind::Bricks, -3.0, 0.75),
    (PierGameKind::Worm, -1.8, 0.75),
    (PierGameKind::Bricks, -0.6, 0.75),
    (PierGameKind::Worm, 0.6, 0.75),
    (PierGameKind::Bricks, 1.8, 0.75),
    (PierGameKind::Worm, 3.0, 0.75),
];

/// The games of the row of stalls, from the right of whoever looks at them,
/// each with the colour of its stall.
const STALLS: [(PierGameKind, [u8; 3]); 3] = [
    (PierGameKind::Bottles, [196, 40, 36]),
    (PierGameKind::Rings, [28, 104, 170]),
    (PierGameKind::Balloons, [232, 160, 32]),
];
/// How far the middles of two stalls are apart, in metres.
const STALLS_APART_M: f32 = 3.4;
/// How high the bulbs hang between the stalls and where, before their
/// fronts, in metres.
const BULBS_AT_M: (f32, f32) = (3.35, -0.95);

fn game(kind: PierGameKind, at: Vec3, turned_rad: f32) -> GameSpot {
    GameSpot {
        stand: GameStand::Game(kind),
        at,
        turned_rad,
    }
}

/// A bulb that shines.
fn bulb(at: Vec3) -> Piece {
    let glass = paint([255, 226, 170]);
    Piece::drum(at, Vec3::splat(0.09), 0.6, glass).glowing(BULB_LIGHT)
}

/// A row of bulbs on a wire between two places, which sags.
fn bulbs(kit: &mut Kit, from: Vec3, to: Vec3, count: u16) {
    const SAGS_M: f32 = 0.22;
    let wire = paint([30, 30, 32]);
    let at = |step: u16| {
        let share = f32::from(step) / f32::from(count);
        from.lerp(to, share) - Vec3::Y * (SAGS_M * 4.0 * share * (1.0 - share))
    };
    for step in 0..count {
        kit.add(Piece::bar(at(step), at(step + 1), 0.02, wire));
    }
    for step in 1..count {
        kit.add(bulb(at(step) - Vec3::Y * 0.06));
    }
}

/// The stalls, with a wire of bulbs before them. The front is where one
/// stands to throw.
pub(crate) fn stalls() -> LandmarkModel {
    let post = paint([236, 226, 204]);
    let mut kit = Kit::default();
    let mut games = Vec::new();
    let mut aside = -STALLS_APART_M;
    for (kind, color) in STALLS {
        let spot = game(kind, Vec3::X * aside, PI);
        kit.add_all(spot.pieces(paint(color)), Vec3::ZERO, Quat::IDENTITY);
        games.push(spot);
        aside += STALLS_APART_M;
    }
    let (up, before) = BULBS_AT_M;
    let end = STALLS_APART_M * 1.5;
    for side in [-1.0_f32, 1.0] {
        let foot = Vec3::new(side * end, 0.0, before);
        kit.post(foot, up + 0.1, 0.09, post);
        kit.prism(8, foot, 0.32, 0.12, 1.0, post);
        kit.dome(foot + Vec3::Y * (up + 0.1), 0.16, 0.12, post);
        let hangs = |x: f32| Vec3::new(x, up, before);
        bulbs(&mut kit, hangs(0.0), hangs(side * end), 12);
        // From each post back to the roof of the stall beside it.
        let roof = Vec3::new(side * (end - 0.25), 2.62, 1.2);
        kit.add(Piece::bar(foot + Vec3::Y * up, roof, 0.03, post));
    }
    LandmarkModel {
        games,
        ..kit.finish_of("pier stalls", Material::Wood)
    }
}

/// The arcade: a long low hall with two arched doorways towards the stalls
/// and one towards the roadway of the pier.
pub(crate) fn arcade() -> LandmarkModel {
    let cream = paint([238, 226, 196]);
    let teal = paint([38, 122, 134]);
    let red = paint([186, 44, 48]);
    let trim = paint([250, 246, 234]);
    let roof = paint([120, 116, 110]);
    let night = paint([64, 52, 108]);
    let [long, deep] = HALF_M;
    let mut kit = Kit::default();
    let window = Opening {
        wide: 1.5,
        high: 1.0,
        arched: true,
        frame: trim,
        lit: true,
    };
    let (door_wide, door_high) = DOOR_M;
    let corners = [[-long, -deep], [long, -deep], [long, deep], [-long, deep]];
    let [left, right, back_right, back_left] = corners;
    let middle = [0.0, -deep];
    // The front in two halves, each with its doorway, and the end towards the
    // roadway.
    for wall in [
        Wall::new(left, middle),
        Wall::new(middle, right),
        Wall::new(back_left, left),
    ] {
        let way = (wall.long * 0.5, door_wide, door_high);
        wall.with_doorway(&mut kit, [0.0, TOP_M], THICK_M, way, cream);
        let indoors = wall.inside(THICK_M + BOARDS_M);
        // The boards end behind the frame, or their edge would show in the arch.
        let behind = (way.0, door_wide + 2.0 * BOARDS_BACK_M, door_high);
        indoors.with_doorway(&mut kit, [0.0, CEILING_M], BOARDS_M, behind, night);
        for face in [wall, indoors] {
            face.door_frame(&mut kit, 0.0, way, trim);
        }
        let beside = door_wide * 0.5 + 0.1;
        for along in [
            [0.0, wall.long * 0.5 - beside],
            [wall.long * 0.5 + beside, wall.long],
        ] {
            wall.slab(&mut kit, along, [0.0, 0.7], [0.0, 0.05], teal);
        }
        if wall.long > 8.0 {
            for along in [1.9, wall.long - 1.9] {
                wall.opening(&mut kit, along, 1.0, &window);
            }
        }
    }
    for wall in [
        Wall::new(right, back_right),
        Wall::new(back_right, back_left),
    ] {
        let all = [0.0, wall.long];
        wall.slab(&mut kit, all, [0.0, TOP_M], [-THICK_M, 0.0], cream);
        let boards = [-THICK_M - BOARDS_M, -THICK_M];
        wall.slab(&mut kit, all, [0.0, CEILING_M], boards, night);
    }
    // A band and a cap all round.
    for wall in Wall::of_box([-long, long], [-deep, deep]) {
        let all = [0.0, wall.long];
        wall.slab(&mut kit, all, [3.55, 3.75], [0.0, 0.09], red);
        wall.slab(&mut kit, all, [TOP_M, TOP_M + 0.14], [-0.33, 0.12], trim);
    }
    let within = [long - THICK_M, deep - THICK_M];
    let across = [[-within[0], within[0]], [-within[1], within[1]]];
    kit.slab(across[0], [CEILING_M, CEILING_M + 0.2], across[1], roof);
    signs(&mut kit, red, trim);
    let games = inside(&mut kit, within);
    LandmarkModel {
        rooms: vec![Room {
            low: Vec3::new(-within[0], 0.0, -within[1]),
            high: Vec3::new(within[0], CEILING_M, within[1]),
            lights: LIGHTS_AT_M
                .map(|x| RoomLight {
                    at: Vec3::new(x, CEILING_M - 0.4, 0.0),
                    lumens: HALL_LUMENS,
                    reach_m: 14.0,
                })
                .to_vec(),
        }],
        games,
        ..kit.finish("arcade")
    }
}

/// The signs over the front and over the end towards the roadway, each with
/// bulbs round it.
fn signs(kit: &mut Kit, red: [f32; 4], trim: [f32; 4]) {
    let [long, deep] = HALF_M;
    let walls = Wall::of_box([-long, long], [-deep, deep]);
    // The front is the first of them and the end the last.
    for (wall, high) in [(walls[0], 1.15_f32), (walls[3], 0.95)] {
        let wide = high * 5.4;
        let middle = wall.long * 0.5;
        let along = [middle - wide * 0.5, middle + wide * 0.5];
        let foot = 3.95;
        let up = [foot, foot + high * 1.7];
        wall.slab(kit, along, up, [0.0, 0.22], red);
        let mut words = Kit::default();
        for piece in lettering("ARCADE", high, 0.08, trim) {
            words.add(piece.glowing(SIGN_LIGHT));
        }
        let mut lamp = Kit::default();
        let columns = (wide / 0.3).round() as u16;
        for step in 0..=columns {
            let x = wide * (f32::from(step) / f32::from(columns) - 0.5);
            for y in [-0.76_f32, 0.76] {
                let at = Vec3::new(x * 0.97, y * high, 0.0);
                lamp.add(bulb(at));
            }
        }
        let out = if wall.long > 10.0 { deep } else { long } + 0.25;
        let at = wall.turned().rotate(-Vec3::Z * out) + Vec3::Y * (foot + high * 0.85);
        kit.add_all(words.into_pieces(), at, wall.turned());
        kit.add_all(lamp.into_pieces(), at, wall.turned());
    }
}

/// What stands in the hall, and where its games are: the floor, tubes of
/// light under the ceiling, the machines and the counter for prizes.
fn inside(kit: &mut Kit, [long, deep]: [f32; 2]) -> Vec<GameSpot> {
    let dark = paint([38, 34, 62]);
    let light = paint([92, 46, 112]);
    let glass = paint([210, 230, 240]);
    let trim = paint([250, 246, 234]);
    kit.slab([-long, long], [0.0, 0.03], [-deep, deep], dark);
    // A row of squares on the carpet.
    for square in 0..12_u8 {
        let x = (f32::from(square) - 5.5) * 1.9;
        let turned = Quat::from_rotation_y(PI * 0.25);
        let on = Piece::block(Vec3::new(x, 0.032, -1.2), Vec3::new(0.7, 0.006, 0.7), light);
        kit.add(on.turned(turned));
    }
    for (side, shines) in [-1.0_f32, 1.0].into_iter().zip(TUBE_LIGHTS) {
        for part in 0..6_u8 {
            let x = (f32::from(part) - 2.5) * (long / 3.0);
            let tube = Piece::block(
                Vec3::new(x, CEILING_M - 0.12, side * (deep - 0.35)),
                Vec3::new(long / 3.0 - 0.3, 0.06, 0.06),
                glass,
            );
            kit.add(tube.glowing(shines));
        }
    }
    let mut games = Vec::new();
    for (kind, x, back_m) in AT_THE_BACK {
        let front = deep - OFF_WALL_M - back_m;
        games.push(game(kind, Vec3::new(x, 0.03, front), PI));
    }
    for (kind, x, back_m) in AT_THE_FRONT {
        let front = -deep + OFF_WALL_M + back_m;
        games.push(game(kind, Vec3::new(x, 0.03, front), 0.0));
    }
    let counter = GameSpot {
        stand: GameStand::Prizes,
        at: Vec3::new(long - COUNTER_BACK_M, 0.03, 0.0),
        turned_rad: -FRAC_PI_2,
    };
    games.push(counter);
    let mut words = Kit::default();
    for piece in lettering("PRIZES", 0.55, 0.06, trim) {
        words.add(piece.glowing(SIGN_LIGHT));
    }
    let over = Vec3::new(long - 0.2, 3.35, 0.0);
    kit.add_all(words.into_pieces(), over, Quat::from_rotation_y(FRAC_PI_2));
    let tones = [[176, 34, 44], [24, 88, 158], [222, 142, 26], [30, 128, 88]];
    for (spot, tone) in games.iter().zip(tones.into_iter().cycle()) {
        kit.add_all(spot.pieces(paint(tone)), Vec3::ZERO, Quat::IDENTITY);
    }
    games
}
