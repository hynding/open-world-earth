//! Public buildings across Los Angeles: two city halls, a railway station, a library, a hall of
//! a university, the auditorium in Santa Monica and the guest house on its beach.

use crate::kit::{Kit, Opening, Storeys, Wall, paint};
use ow_assembly::{Piece, PieceShape};
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;

/// A plain window of this size.
fn window(wide: f32, high: f32, frame: [f32; 4]) -> Opening {
    Opening {
        wide,
        high,
        arched: false,
        frame,
        lit: true,
    }
}

/// The same with a round arch over it.
fn arched(wide: f32, high: f32, frame: [f32; 4]) -> Opening {
    Opening {
        arched: true,
        ..window(wide, high, frame)
    }
}

/// The walls of a box whose middle is at a place.
fn square(middle: [f32; 2], half: f32) -> ([f32; 2], [f32; 2]) {
    (
        [middle[0] - half, middle[0] + half],
        [middle[1] - half, middle[1] + half],
    )
}

/// Steps before a door, from the ground at `down` up to the floor at 0, as wide as `x` says and
/// out from `z` along -Z.
fn steps(kit: &mut Kit, x: [f32; 2], z: f32, down: f32, color: [f32; 4]) {
    let count = (down / 0.17).ceil().max(1.0) as u8;
    for step in 0..count {
        let low = f32::from(step) * down / f32::from(count);
        let out = 0.36 * f32::from(step + 1);
        kit.slab(x, [-down - 0.5, -low], [z - out, z], color);
    }
}

/// The city hall of Los Angeles, of 1928: a white tower with piers up its whole height over two
/// broader blocks, and on top an open storey of columns under a stepped pyramid.
pub(crate) fn los_angeles_city_hall() -> LandmarkModel {
    let stone = paint([226, 220, 204]);
    let pale = paint([240, 236, 224]);
    let granite = paint([172, 168, 160]);
    let dark = paint([66, 70, 76]);
    let bronze = paint([96, 74, 48]);
    let mut kit = Kit::default();
    let look = Storeys {
        wall: stone,
        trim: pale,
        window: window(1.7, 2.5, dark),
        floors: 4,
        foot: 3.0,
        bay: 4.4,
    };
    kit.slab([-66.2, 66.2], [-8.0, 0.4], [-37.6, 40.6], granite);
    kit.storeys([-65.6, 65.6], [0.0, 21.0], [-37.0, 40.0], &look);
    kit.storeys(
        [-34.0, 34.0],
        [21.0, 45.0],
        [-27.0, 30.0],
        &Storeys {
            floors: 6,
            foot: 1.0,
            ..look
        },
    );
    // The way in: a porch of tall columns, and bronze doors behind it.
    for x in [-15.0_f32, -9.0, -3.0, 3.0, 9.0, 15.0] {
        kit.post(Vec3::new(x, 0.0, -42.6), 11.5, 1.7, pale);
        kit.slab([x - 1.1, x + 1.1], [0.0, 0.7], [-43.7, -41.5], pale);
        kit.slab([x - 1.1, x + 1.1], [11.1, 11.7], [-43.7, -41.5], pale);
    }
    kit.slab([-17.0, 17.0], [11.7, 15.2], [-44.0, -37.0], stone);
    kit.slab([-17.4, 17.4], [15.2, 15.9], [-44.4, -37.0], pale);
    kit.slab([-17.4, 17.4], [-3.0, 0.0], [-44.4, -37.0], granite);
    steps(&mut kit, [-17.4, 17.4], -44.4, 0.6, granite);
    let front = Wall::new([-66.0, -37.0], [66.0, -37.0]);
    for along in [57.0, 66.0, 75.0] {
        front.opening(&mut kit, along, 0.0, &arched(3.2, 5.4, bronze));
    }
    // The tower. Its windows stand in tall slots between the piers.
    const TOWER_M: [f32; 2] = [45.0, 104.0];
    let (x, z) = square([0.0, 1.5], 16.5);
    kit.slab(x, TOWER_M, z, stone);
    for wall in Wall::of_box(x, z) {
        for side in [[0.0, 5.2], [wall.long - 5.2, wall.long]] {
            wall.slab(&mut kit, side, [45.0, 105.2], [-0.5, 0.9], stone);
        }
        for bay in 0..9_u8 {
            let at = 6.4 + f32::from(bay) * 2.52;
            wall.slab(
                &mut kit,
                [at - 0.5 + 1.25, at + 0.5 + 1.25],
                [45.0, 106.2],
                [-0.1, 0.75],
                pale,
            );
            for floor in 0..15_u8 {
                let sill = 46.6 + f32::from(floor) * 3.85;
                let lit = (bay * 5 + floor * 3) % 4 != 0;
                let one = Opening {
                    lit,
                    ..window(1.15, 2.2, dark)
                };
                wall.opening(&mut kit, at, sill, &one);
            }
        }
        for end in [2.6, wall.long - 2.6] {
            for floor in 0..14_u8 {
                let one = window(1.0, 1.9, dark);
                let sill = 47.0 + f32::from(floor) * 3.85;
                wall.slab(
                    &mut kit,
                    [end - 0.5, end + 0.5],
                    [sill, sill + one.high],
                    [0.0, 0.94],
                    dark,
                );
            }
        }
    }
    // The open storey, with a room behind its columns.
    let (x, z) = square([0.0, 1.5], 14.6);
    kit.slab(x, [104.0, 107.4], z, pale);
    let (x, z) = square([0.0, 1.5], 10.2);
    kit.slab(x, [107.4, 117.0], z, stone);
    for wall in Wall::of_box(x, z) {
        wall.openings(
            &mut kit,
            [2.0, wall.long - 2.0],
            108.0,
            5,
            &window(1.8, 6.4, bronze),
        );
    }
    let (x, z) = square([0.0, 1.5], 13.4);
    for wall in Wall::of_box(x, z) {
        for post in 0..8_u8 {
            let at = 0.9 + f32::from(post) * (wall.long - 1.8) / 7.0;
            wall.slab(
                &mut kit,
                [at - 0.75, at + 0.75],
                [107.4, 116.0],
                [-1.5, 0.0],
                pale,
            );
        }
    }
    let (x, z) = square([0.0, 1.5], 14.0);
    kit.slab(x, [116.0, 118.6], z, stone);
    for step in 0..9_u8 {
        let half = 12.4 - f32::from(step) * 1.02;
        let low = 118.6 + f32::from(step) * 1.35;
        let (x, z) = square([0.0, 1.5], half);
        kit.slab(
            x,
            [low, low + 1.35],
            z,
            if step % 2 == 0 { pale } else { stone },
        );
    }
    kit.prism(4, Vec3::new(0.0, 130.7, 1.5), 7.0, 3.2, 0.5, stone);
    kit.prism(8, Vec3::new(0.0, 133.9, 1.5), 2.6, 2.4, 0.9, pale);
    kit.add(
        Piece::drum(
            Vec3::new(0.0, 136.9, 1.5),
            Vec3::new(1.5, 1.2, 1.5),
            1.0,
            paint([240, 226, 190]),
        )
        .glowing([8.0, 6.6, 3.6]),
    );
    kit.finish("city hall of Los Angeles")
}

/// The railway station of Los Angeles, of 1939: white walls and tiled roofs as of a mission, with
/// tall arches in front and a clock tower beside them.
pub(crate) fn union_station() -> LandmarkModel {
    let white = paint([238, 230, 212]);
    let tile = paint([168, 88, 58]);
    let band = paint([150, 92, 66]);
    let dark = paint([62, 50, 42]);
    let stone = paint([196, 184, 164]);
    let mut kit = Kit::default();
    let arch = arched(4.6, 7.0, dark);
    // (x, walls, roof, z): each a hall with a tiled roof.
    for (x, high, roof, z, ridge) in [
        ([-73.0, -40.0], 11.0, 4.4, [14.0, 40.0], 1.0),
        ([-25.0, 30.0], 13.5, 5.2, [5.0, 40.0], 1.0),
        ([32.0, 74.0], 12.5, 5.4, [11.5, 40.0], 1.0),
        ([-15.0, 15.0], 12.6, 5.0, [40.0, 131.0], 1.0),
        ([-120.0, -76.0], 4.6, 2.2, [5.5, 14.0], 1.0),
        ([75.0, 142.0], 4.6, 2.2, [11.0, 19.0], 1.0),
        ([-41.0, 104.0], 7.0, 2.6, [131.0, 156.0], 0.9),
        ([-40.0, -15.0], 6.0, 2.0, [40.0, 92.0], 0.8),
        ([15.0, 32.0], 6.0, 2.0, [40.0, 92.0], 0.8),
    ] {
        kit.slab(x, [-4.0, high], z, white);
        let eaves = 0.7;
        kit.slab(
            [x[0] - eaves, x[1] + eaves],
            [high, high + 0.35],
            [z[0] - eaves, z[1] + eaves],
            band,
        );
        kit.roof(
            [x[0] - eaves, x[1] + eaves],
            [high + 0.35, high + roof],
            [z[0] - eaves, z[1] + eaves],
            ridge,
            tile,
        );
        for wall in Wall::of_box(x, z) {
            // A painted band along the foot, as high as a person's waist.
            wall.slab(&mut kit, [0.0, wall.long], [-4.0, 1.3], [0.0, 0.09], band);
        }
    }
    // The hall with the doors: three high windows, and the great arch in the middle of them.
    let front = Wall::new([-25.0, 5.0], [30.0, 5.0]);
    for (along, wide, high) in [(10.0, 5.0, 6.4), (45.0, 5.0, 6.4)] {
        front.opening(&mut kit, along, 1.6, &arched(wide, high, dark));
    }
    front.opening(&mut kit, 27.5, 0.0, &arched(9.0, 7.6, stone));
    for side in [-1.0_f32, 1.0] {
        let along = [27.5 + side * 5.6 - 0.5, 27.5 + side * 5.6 + 0.5];
        front.slab(&mut kit, along, [0.0, 12.4], [0.0, 0.3], stone);
    }
    kit.add_all(
        ow_assembly::lettering("UNION STATION", 1.1, 0.15, dark),
        Vec3::new(2.5, 12.9, 4.9),
        Quat::IDENTITY,
    );
    for (x, z, count) in [([32.0, 74.0], 11.5, 5), ([-73.0, -40.0], 14.0, 4)] {
        let wall = Wall::new([x[0], z], [x[1], z]);
        wall.openings(&mut kit, [1.0, wall.long - 1.0], 1.8, count, &arch);
    }
    let low = arched(2.4, 2.4, dark);
    for (x, z, count) in [([-120.0, -76.0], 5.5, 10), ([75.0, 142.0], 11.0, 15)] {
        let wall = Wall::new([x[0], z], [x[1], z]);
        wall.openings(&mut kit, [0.6, wall.long - 0.6], 0.0, count, &low);
    }
    for (x, out) in [([-15.0, 15.0], 92.0), ([-41.0, 104.0], 131.0)] {
        for wall in Wall::of_box(x, [out, if out < 100.0 { 131.0 } else { 156.0 }]) {
            let bays = (wall.long / 7.5) as u16;
            let high = if out < 100.0 { 6.5 } else { 3.2 };
            let one = arched(3.0, high, dark);
            wall.openings(&mut kit, [1.0, wall.long - 1.0], 1.6, bays, &one);
        }
    }
    // The clock tower.
    let at = Vec3::new(37.5, 0.0, 9.5);
    let (x, z) = square([at.x, at.z], 4.4);
    kit.slab(x, [-4.0, 27.5], z, white);
    let (bx, bz) = square([at.x, at.z], 4.8);
    kit.slab(bx, [27.5, 28.3], bz, band);
    let (tx, tz) = square([at.x, at.z], 3.9);
    kit.slab(tx, [28.3, 33.6], tz, white);
    for (wall, top) in Wall::of_box(x, z).iter().zip(Wall::of_box(tx, tz)) {
        wall.slab(&mut kit, [3.4, 5.4], [5.0, 17.0], [0.0, 0.06], dark);
        let middle = (wall.long * 0.5, 22.6);
        wall.disc(&mut kit, middle, 5.2, 0.14, dark);
        wall.disc(&mut kit, middle, 4.7, 0.2, white);
        let mut hands = Kit::default();
        for hour in 0..12_u8 {
            let turned = Quat::from_rotation_z(f32::from(hour) * std::f32::consts::TAU / 12.0);
            let mark = Piece::block(Vec3::Y * 2.0, Vec3::new(0.16, 0.5, 0.08), dark);
            hands.add(mark.carried(Vec3::ZERO, turned));
        }
        for (turn, long) in [(-0.9_f32, 1.9), (1.0, 1.3)] {
            let hand = Piece::block(Vec3::Y * (long * 0.5), Vec3::new(0.18, long, 0.08), dark);
            hands.add(hand.carried(Vec3::ZERO, Quat::from_rotation_z(turn)));
        }
        let middle = at + Vec3::Y * 22.6 + wall.turned().rotate(Vec3::Z * -4.64);
        kit.add_all(hands.into_pieces(), middle, wall.turned());
        top.openings(&mut kit, [0.7, 7.1], 28.9, 2, &arched(1.7, 2.3, dark));
    }
    let (x, z) = square([at.x, at.z], 4.3);
    kit.slab(x, [33.6, 34.2], z, band);
    kit.prism(4, Vec3::new(at.x, 34.2, at.z), 7.8, 2.6, 0.35, white);
    kit.prism(8, Vec3::new(at.x, 36.8, at.z), 2.6, 1.6, 0.9, white);
    kit.prism(8, Vec3::new(at.x, 38.4, at.z), 2.8, 1.6, 0.0, tile);
    kit.finish("railway station")
}

/// The central library of Los Angeles, of 1926, with its newer wing behind: plain blocks that
/// step up to a tower with a pyramid of coloured tiles.
pub(crate) fn central_library() -> LandmarkModel {
    let buff = paint([224, 208, 178]);
    let pale = paint([236, 224, 198]);
    let dark = paint([74, 62, 52]);
    let blue = paint([38, 92, 148]);
    let gold = paint([214, 160, 56]);
    let red = paint([170, 74, 48]);
    let green = paint([66, 122, 104]);
    let mut kit = Kit::default();
    let middle = [8.5, 0.0];
    let look = Storeys {
        wall: buff,
        trim: pale,
        window: window(1.9, 2.9, dark),
        floors: 3,
        foot: 2.0,
        bay: 5.6,
    };
    kit.storeys([-19.0, 37.0], [-5.0, 13.0], [-48.0, 52.0], &look);
    kit.storeys(
        [-10.0, 27.0],
        [13.0, 21.5],
        [-36.0, 36.0],
        &Storeys {
            floors: 1,
            foot: 1.5,
            bay: 4.0,
            window: window(1.5, 4.6, dark),
            ..look
        },
    );
    kit.slab([-4.0, 21.0], [21.5, 27.0], [-16.0, 16.0], buff);
    // The doors, in a tall slot between two piers with figures on them.
    let front = Wall::new([-19.0, -48.0], [37.0, -48.0]);
    for along in [21.0, 34.0] {
        front.slab(
            &mut kit,
            [along - 2.4, along + 2.4],
            [-5.0, 17.0],
            [-1.0, 5.0],
            buff,
        );
        front.slab(
            &mut kit,
            [along - 1.0, along + 1.0],
            [11.0, 18.4],
            [4.4, 5.4],
            pale,
        );
    }
    front.slab(&mut kit, [23.4, 31.6], [9.0, 15.5], [-1.0, 1.6], pale);
    front.opening(&mut kit, 27.5, 0.0, &window(5.0, 6.8, dark));
    steps(&mut kit, [4.6, 12.4], -48.0, 0.9, pale);
    // The tower.
    let (x, z) = square(middle, 9.5);
    kit.slab(x, [27.0, 42.0], z, buff);
    for wall in Wall::of_box(x, z) {
        for corner in [0.0, wall.long - 3.4] {
            wall.slab(
                &mut kit,
                [corner, corner + 3.4],
                [21.5, 43.6],
                [-3.0, 0.5],
                pale,
            );
        }
        wall.openings(
            &mut kit,
            [3.8, wall.long - 3.8],
            29.0,
            4,
            &window(1.3, 9.0, dark),
        );
    }
    let (x, z) = square(middle, 8.6);
    kit.slab(x, [42.0, 44.0], z, buff);
    // Bands of tile, and a sun on each side of the pyramid.
    for (step, color) in [blue, gold, blue, green, gold, red].into_iter().enumerate() {
        let low = 44.0 + step as f32 * 1.55;
        let wide = 16.0 - step as f32 * 2.3;
        kit.prism(
            4,
            Vec3::new(middle[0], low, middle[1]),
            wide,
            1.55,
            1.0 - 2.3 / wide,
            color,
        );
    }
    kit.around(Vec3::new(middle[0], 47.0, middle[1]), 4, |_, kit| {
        let lean = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 - 0.64);
        let sun = Piece::drum(Vec3::ZERO, Vec3::new(3.6, 0.3, 3.6), 1.0, gold);
        kit.add(sun.turned(lean).carried(Vec3::Z * -5.9, Quat::IDENTITY));
    });
    kit.prism(
        8,
        Vec3::new(middle[0], 53.2, middle[1]),
        1.5,
        1.9,
        0.8,
        pale,
    );
    kit.dome(Vec3::new(middle[0], 55.1, middle[1]), 1.7, 1.5, gold);
    // The wing of 1993, with a hall of glass between its two halves.
    let wing = Storeys {
        floors: 2,
        foot: 1.0,
        ..look
    };
    kit.storeys([-30.5, -1.5], [-8.0, 10.0], [52.0, 98.0], &wing);
    kit.storeys([18.5, 42.0], [-8.0, 10.0], [52.0, 98.0], &wing);
    kit.slab([-1.5, 18.5], [-8.0, 12.0], [52.0, 97.0], pale);
    kit.roof(
        [-2.5, 19.5],
        [12.0, 17.0],
        [51.0, 98.0],
        1.0,
        paint([104, 148, 144]),
    );
    kit.finish("central library")
}

/// One of the towers of Royce Hall, of brick with bands of pale stone, standing at a place.
fn brick_tower(
    kit: &mut Kit,
    middle: [f32; 2],
    (brick, stone, tile): ([f32; 4], [f32; 4], [f32; 4]),
) {
    let (x, z) = square(middle, 4.3);
    kit.slab(x, [-2.0, 27.0], z, brick);
    for wall in Wall::of_box(x, z) {
        for (row, sill) in [6.0, 11.0, 16.0].into_iter().enumerate() {
            let count = 1 + row as u16;
            wall.openings(
                kit,
                [1.2, wall.long - 1.2],
                sill,
                count,
                &arched(1.0, 2.0, stone),
            );
        }
        for up in [4.6, 9.8, 15.0, 20.4, 26.8] {
            wall.slab(
                kit,
                [-0.12, wall.long + 0.12],
                [up, up + 0.45],
                [-0.3, 0.16],
                stone,
            );
        }
        // Where the bells would be.
        let bells = arched(1.35, 3.5, stone);
        wall.openings(kit, [0.7, wall.long - 0.7], 21.6, 4, &bells);
    }
    kit.prism(
        4,
        Vec3::new(middle[0], 27.2, middle[1]),
        9.4,
        2.6,
        0.15,
        tile,
    );
}

/// Royce Hall, of 1929, as a church of Milan is: a brick front with a porch of arches between
/// two towers that are not quite alike, and a large hall behind.
pub(crate) fn royce_hall() -> LandmarkModel {
    let brick = paint([182, 112, 84]);
    let stone = paint([226, 206, 176]);
    let tile = paint([168, 92, 62]);
    let dark = paint([60, 44, 38]);
    let mut kit = Kit::default();
    let look = Storeys {
        wall: brick,
        trim: stone,
        window: arched(1.5, 2.1, stone),
        floors: 3,
        foot: 1.0,
        bay: 4.6,
    };
    kit.storeys([-39.6, 36.2], [-2.0, 15.0], [-43.0, -24.0], &look);
    kit.roof([-40.2, 36.8], [15.4, 19.0], [-43.6, -23.4], 1.0, tile);
    kit.storeys(
        [-35.0, 37.0],
        [-10.0, 13.5],
        [-24.0, 28.0],
        &Storeys { floors: 4, ..look },
    );
    kit.slab([-14.0, 14.0], [13.5, 20.0], [-22.0, 30.0], brick);
    kit.roof([-15.0, 15.0], [20.0, 25.0], [-23.0, 31.0], 1.0, tile);
    for side in [-41.5_f32, 37.8] {
        let at = Vec3::new(side, -2.0, -33.2);
        kit.prism(16, at, 8.2, 15.0, 1.0, brick);
        kit.prism(16, at + Vec3::Y * 15.0, 9.0, 2.4, 0.1, tile);
    }
    // The porch, in two rows of arches.
    let porch = Wall::new([-9.2, -46.0], [5.8, -46.0]);
    porch.arcade(&mut kit, [-0.4, 7.6], 1.2, (3, 3.4, 3.8), stone);
    porch.arcade(&mut kit, [7.6, 13.0], 1.0, (7, 1.5, 3.2), brick);
    kit.slab([-9.2, 5.8], [7.2, 7.6], [-46.0, -43.0], stone);
    kit.roof([-9.8, 6.4], [13.0, 16.0], [-46.4, -42.0], 1.0, tile);
    let doors = Wall::new([-9.2, -43.0], [5.8, -43.0]);
    doors.openings(&mut kit, [0.4, 14.6], -0.3, 3, &arched(2.4, 2.9, dark));
    kit.slab([-18.0, 14.6], [-2.0, -0.3], [-47.5, -43.0], stone);
    steps(&mut kit, [-9.0, 5.6], -47.5, 1.0, stone);
    for middle in [-13.5, 10.1] {
        brick_tower(&mut kit, [middle, -41.9], (brick, stone, tile));
    }
    kit.finish("hall of a university")
}

/// The city hall of Pasadena, of 1927: three storeys round a court, a small domed tower at each
/// corner, and over the way in a great one of arches, columns and a tiled dome.
pub(crate) fn pasadena_city_hall() -> LandmarkModel {
    let cream = paint([236, 216, 182]);
    let pale = paint([246, 234, 208]);
    let tile = paint([190, 108, 72]);
    let dark = paint([78, 64, 54]);
    let mut kit = Kit::default();
    let look = Storeys {
        wall: cream,
        trim: pale,
        window: arched(1.6, 2.1, pale),
        floors: 3,
        foot: 0.8,
        bay: 4.6,
    };
    // Four wings round the court, which is open to the sky.
    const WALLS_M: f32 = 13.6;
    for (x, z) in [
        ([-57.0, -15.0], [-29.5, -14.5]),
        ([5.0, 47.5], [-29.5, -14.5]),
        ([-57.0, -36.0], [-14.5, 41.5]),
        ([32.0, 47.5], [-14.5, 41.5]),
    ] {
        kit.storeys(x, [-3.5, WALLS_M], z, &look);
        kit.roof(
            [x[0] - 0.6, x[1] + 0.6],
            [WALLS_M + 0.4, WALLS_M + 3.4],
            [z[0] - 0.6, z[1] + 0.6],
            0.9,
            tile,
        );
    }
    let back = Wall::new([-36.0, 29.0], [32.0, 29.0]);
    back.arcade(&mut kit, [-0.6, 5.4], 1.0, (13, 3.4, 2.6), cream);
    kit.slab([-36.0, 32.0], [5.4, 5.9], [28.0, 31.0], pale);
    for corner in [[-54.0, -26.5], [44.5, -26.5], [-54.0, 38.5], [44.5, 38.5]] {
        let (x, z) = square(corner, 4.2);
        kit.slab(x, [-3.5, 19.0], z, cream);
        for wall in Wall::of_box(x, z) {
            wall.opening(&mut kit, 4.2, 14.6, &arched(2.4, 2.0, dark));
            wall.slab(&mut kit, [-0.3, 8.7], [18.6, 19.4], [-0.4, 0.3], pale);
        }
        let at = Vec3::new(corner[0], 19.4, corner[1]);
        kit.prism(8, at, 6.6, 2.6, 1.0, cream);
        kit.dome(at + Vec3::Y * 2.6, 6.4, 3.0, tile);
        kit.post(at + Vec3::Y * 5.4, 1.8, 0.7, pale);
    }
    // The great tower. One walks through under it into the court.
    let (cx, cz) = (-5.0, -23.0);
    let half = 12.5;
    for (px, pz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let x = cx + px * (half - 3.6);
        let z = cz + pz * (half - 3.6);
        kit.slab([x - 3.6, x + 3.6], [-3.5, 21.0], [z - 3.6, z + 3.6], cream);
    }
    let (x, z) = square([cx, cz], half);
    for wall in Wall::of_box(x, z) {
        wall.with_doorway(
            &mut kit,
            [-0.5, 21.0],
            1.6,
            (wall.long * 0.5, 9.6, 9.4),
            cream,
        );
        wall.slab(
            &mut kit,
            [-0.4, wall.long + 0.4],
            [20.6, 21.6],
            [-0.6, 0.5],
            pale,
        );
        for along in [3.4, wall.long - 3.4] {
            wall.opening(&mut kit, along, 13.0, &arched(1.6, 2.6, dark));
        }
    }
    kit.slab(x, [21.0, 22.6], z, cream);
    steps(&mut kit, [cx - 9.0, cx + 9.0], cz - half, 1.0, pale);
    let top = Vec3::new(cx, 22.6, cz);
    kit.prism(16, top, 21.0, 3.0, 0.96, cream);
    kit.prism(16, top + Vec3::Y * 3.0, 14.4, 12.0, 1.0, cream);
    kit.around(top + Vec3::Y * 3.0, 16, |index, kit| {
        kit.post(Vec3::new(0.0, 0.0, -9.1), 9.6, 1.1, pale);
        if index % 2 == 0 {
            let wall = Wall::new([-1.2, -7.2], [1.2, -7.2]);
            wall.opening(kit, 1.2, 1.0, &arched(1.8, 4.6, dark));
        }
    });
    kit.prism(16, top + Vec3::Y * 12.6, 20.4, 1.2, 1.0, pale);
    kit.prism(16, top + Vec3::Y * 13.8, 17.0, 2.6, 0.97, cream);
    kit.dome(top + Vec3::Y * 16.4, 16.4, 8.6, tile);
    kit.around(top + Vec3::Y * 16.4, 8, |_, kit| {
        // Ribs up the dome.
        let at = |turn: f32| Vec3::new(0.0, 8.7 * turn.sin(), -8.3 * turn.cos());
        for step in 0..5_u8 {
            let turn = f32::from(step) * 0.28;
            kit.add(Piece::bar(at(turn), at(turn + 0.28), 0.35, pale));
        }
    });
    let lantern = top + Vec3::Y * 24.6;
    kit.prism(8, lantern, 6.2, 1.2, 1.0, pale);
    kit.around(lantern + Vec3::Y * 1.2, 8, |_, kit| {
        kit.post(Vec3::new(0.0, 0.0, -2.4), 5.0, 0.55, pale);
    });
    kit.prism(8, lantern + Vec3::Y * 6.2, 6.0, 0.9, 1.0, pale);
    kit.dome(lantern + Vec3::Y * 7.1, 5.0, 3.2, tile);
    kit.post(lantern + Vec3::Y * 10.1, 1.6, 0.8, pale);
    kit.post(lantern + Vec3::Y * 11.7, 2.6, 0.16, dark);
    kit.slab(
        [cx - 0.6, cx + 0.6],
        [lantern.y + 13.1, lantern.y + 13.3],
        [cz - 0.08, cz + 0.08],
        dark,
    );
    // The fountain in the court.
    let pool = Vec3::new(-2.0, -0.4, 7.0);
    kit.prism(12, pool, 7.0, 0.9, 1.0, pale);
    kit.prism(
        12,
        pool + Vec3::Y * 0.9,
        6.2,
        0.04,
        1.0,
        paint([74, 128, 136]),
    );
    kit.post(pool, 2.4, 0.5, pale);
    kit.prism(12, pool + Vec3::Y * 2.3, 2.6, 0.4, 1.2, pale);
    kit.finish("city hall of Pasadena")
}

/// The Civic Auditorium of Santa Monica, of 1958: a plain hall behind a wall of glass, which a
/// screen of fins shades and tall tapering pillars of concrete stand before.
pub(crate) fn civic_auditorium() -> LandmarkModel {
    let white = paint([232, 230, 222]);
    let fin = paint([206, 208, 202]);
    let glass = paint([54, 84, 92]);
    let aqua = paint([112, 166, 164]);
    let grey = paint([150, 148, 142]);
    let mut kit = Kit::default();
    kit.slab([-45.0, 42.0], [-2.0, 11.0], [5.0, 48.0], white);
    kit.slab([-36.0, 34.0], [11.0, 15.0], [8.0, 48.0], white);
    kit.slab([-18.0, 11.5], [-2.0, 21.0], [46.0, 72.0], grey);
    for wall in Wall::of_box([-45.0, 42.0], [5.0, 48.0]) {
        wall.slab(
            &mut kit,
            [-0.2, wall.long + 0.2],
            [10.6, 11.4],
            [-0.3, 0.2],
            grey,
        );
    }
    // The front bows a little. Behind the fins the foyer is lit in the evening.
    const BAYS: u8 = 10;
    let bay = |index: f32| {
        let x = -36.0 + index * 7.2;
        let share = index / f32::from(BAYS) * 2.0 - 1.0;
        [x, -6.0 * (1.0 - share * share)]
    };
    let front: Vec<[f32; 2]> = (0..=BAYS).map(|index| bay(f32::from(index))).collect();
    let mut outline = front.clone();
    outline.extend([[36.0, 8.0], [-36.0, 8.0]]);
    kit.fill(&outline, [-0.6, 0.15], grey);
    kit.fill(&outline, [13.4, 14.4], white);
    for pair in front.windows(2) {
        let wall = Wall::new(pair[0], pair[1]);
        let pane = |up: [f32; 2], light: f32| {
            let mut one = Kit::default();
            wall.slab(&mut one, [0.2, wall.long - 0.2], up, [-0.8, -0.7], glass);
            let glow = [3.2 * light, 2.6 * light, 1.5 * light];
            one.into_pieces()
                .into_iter()
                .map(move |it| it.glowing(glow))
        };
        for piece in pane([0.15, 4.2], 1.0).chain(pane([4.6, 13.4], 0.7)) {
            kit.add(piece);
        }
        wall.slab(&mut kit, [0.0, wall.long], [4.2, 4.6], [-1.0, 0.6], white);
        for row in 0..8_u8 {
            let up = 5.2 + f32::from(row) * 1.05;
            wall.slab(
                &mut kit,
                [0.0, wall.long],
                [up, up + 0.12],
                [-0.3, 0.35],
                fin,
            );
        }
        for upright in 1..6_u8 {
            let at = f32::from(upright) * wall.long / 6.0;
            wall.slab(
                &mut kit,
                [at - 0.05, at + 0.05],
                [4.6, 13.4],
                [-0.3, 0.35],
                fin,
            );
        }
    }
    // The pillars: widest at two thirds of their height.
    for at in &front {
        let foot = Vec3::new(at[0], -0.6, at[1] - 1.1);
        for (low, high, from, to) in [
            (0.0, 5.0, 0.7_f32, 1.05),
            (5.0, 11.0, 1.05, 1.5),
            (11.0, 16.5, 1.5, 1.15),
            (16.5, 22.0, 1.15, 0.35_f32),
        ] {
            let wide = from.max(to);
            let size = Vec3::new(wide * 1.5, high - low, wide * 1.5);
            let middle = foot + Vec3::Y * ((low + high) * 0.5);
            let shape = |top: f32| PieceShape::Prism { sides: 8, top };
            kit.add(if to <= from {
                Piece::new(shape(to / from), middle, size, white)
            } else {
                // Wider at the top: the same turned upside down.
                Piece::new(shape(from / to), middle, size, white)
                    .turned(Quat::from_rotation_x(std::f32::consts::PI))
            });
        }
    }
    kit.slab([-9.0, 9.0], [3.6, 3.9], [-12.5, -5.5], aqua);
    for x in [-8.0, 8.0] {
        kit.post(Vec3::new(x, -0.6, -12.0), 4.2, 0.25, white);
    }
    kit.add_all(
        ow_assembly::lettering("CIVIC AUDITORIUM", 0.9, 0.12, paint([24, 62, 74])),
        Vec3::new(0.0, 4.6, -12.3),
        Quat::IDENTITY,
    );
    kit.finish("auditorium")
}

/// The guest house that is left of a great house on the beach, of 1929: white boards, green
/// shutters, and a porch of two storeys along each long side.
pub(crate) fn beach_guest_house() -> LandmarkModel {
    let white = paint([240, 238, 230]);
    let shutter = paint([54, 92, 78]);
    let slate = paint([96, 98, 100]);
    let brick = paint([168, 98, 78]);
    let boards = paint([148, 130, 108]);
    let mut kit = Kit::default();
    let (x, z) = ([-15.6, 15.6], [-5.1, 5.1]);
    kit.slab([-16.0, 16.0], [-1.0, 0.3], [-8.0, 8.0], boards);
    kit.slab(x, [0.3, 6.6], z, white);
    let pane = window(1.1, 1.7, white);
    for (side, wall) in Wall::of_box(x, z).into_iter().enumerate() {
        let bays = (wall.long / 3.4).round() as u16;
        for sill in [1.1, 4.2] {
            wall.openings(&mut kit, [0.6, wall.long - 0.6], sill, bays, &pane);
            let step = (wall.long - 1.2) / f32::from(bays);
            for index in 0..bays {
                let at = 0.6 + step * (f32::from(index) + 0.5);
                for out in [-0.98, 0.72] {
                    let along = [at + out, at + out + 0.26];
                    wall.slab(
                        &mut kit,
                        along,
                        [sill - 0.1, sill + 1.8],
                        [0.0, 0.07],
                        shutter,
                    );
                }
            }
        }
        if side % 2 == 0 {
            // A porch along the long sides.
            for post in 0..8_u8 {
                let at = 0.3 + f32::from(post) * (wall.long - 0.6) / 7.0;
                let along = [at - 0.12, at + 0.12];
                wall.slab(&mut kit, along, [0.3, 6.4], [2.5, 2.74], white);
            }
            let long = [0.0, wall.long];
            wall.slab(&mut kit, long, [3.3, 3.5], [0.0, 2.8], white);
            wall.slab(&mut kit, long, [4.3, 4.38], [2.58, 2.66], white);
            for rail in 0..52_u8 {
                let at = 0.3 + f32::from(rail) * (wall.long - 0.6) / 51.0;
                wall.slab(
                    &mut kit,
                    [at - 0.02, at + 0.02],
                    [3.5, 4.3],
                    [2.6, 2.64],
                    white,
                );
            }
            let middle = wall.long * 0.5;
            let door = window(1.3, 2.4, shutter);
            wall.opening(&mut kit, middle, 0.3, &door);
        }
    }
    kit.slab([-16.2, 16.2], [6.5, 6.8], [-8.2, 8.2], white);
    kit.roof([-16.2, 16.2], [6.8, 10.2], [-8.2, 8.2], 0.72, slate);
    for x in [-10.5, 10.5] {
        kit.slab([x - 0.55, x + 0.55], [7.4, 11.4], [-0.5, 0.5], brick);
        kit.slab([x - 0.65, x + 0.65], [11.4, 11.6], [-0.6, 0.6], white);
    }
    kit.finish("guest house")
}
