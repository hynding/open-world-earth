//! Two large stadiums: bowls of seats that lie in the ground, each round a field of grass.

use crate::kit::{Kit, Wall, paint};
use ow_assembly::{Piece, PieceShape};
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;
use std::f32::consts::{PI, TAU};

/// How many straight lengths a bowl is made of.
const LENGTHS: u16 = 64;

/// A bowl round the origin, which is the middle of its field.
struct Bowl {
    /// Half the width along X and half the length along Z, of the edge of the field and of the
    /// rim, in metres.
    field: [f32; 2],
    rim: [f32; 2],
    /// How high the lowest seats are over the field, and the rim.
    from_m: f32,
    to_m: f32,
    /// How far under the field the ground outside may be.
    down_m: f32,
    concrete: [f32; 4],
    seats: [[f32; 4]; 2],
}

/// How a slope is turned that goes up from one place to another.
fn slope(from: Vec3, to: Vec3) -> Quat {
    let way = to - from;
    let turned = Quat::from_rotation_y(way.x.atan2(way.z));
    turned * Quat::from_rotation_x(-way.y.atan2(way.x.hypot(way.z)))
}

impl Bowl {
    /// The bowl, with the rim as high as `rim_m` says for a turn, in radians from -Z.
    fn build(&self, kit: &mut Kit, rim_m: impl Fn(f32) -> f32) {
        let on = |half: [f32; 2], turn: f32, up: f32| {
            Vec3::new(half[0] * turn.sin(), up, -half[1] * turn.cos())
        };
        for index in 0..LENGTHS {
            let step = TAU / f32::from(LENGTHS);
            let turn = f32::from(index) * step;
            let high = rim_m(turn.min(TAU - turn));
            let low = on(self.field, turn, self.from_m);
            let top = on(self.rim, turn, high);
            let wide = |half: [f32; 2]| {
                let (a, b) = (
                    on(half, turn - step * 0.5, 0.0),
                    on(half, turn + step * 0.5, 0.0),
                );
                a.distance(b)
            };
            let turned = slope(low, top);
            let long = low.distance(top);
            let middle = (low + top) * 0.5;
            let rows = [0.06, 0.2, 0.34, 0.5, 0.64, 0.78, 0.92];
            let plank = Vec3::new(wide(self.rim) * 1.04, 1.2, long);
            kit.add(Piece::block(middle - Vec3::Y * 0.6, plank, self.concrete).turned(turned));
            // Blocks of seats, with a way round between the lower and the upper ones and
            // stairs between each and the next.
            for (row, share) in rows.into_iter().enumerate() {
                if (0.44..0.49).contains(&share) {
                    continue;
                }
                let here = self.field[0] + (self.rim[0] - self.field[0]) * share;
                let there = self.field[1] + (self.rim[1] - self.field[1]) * share;
                let at = Vec3::new(0.0, 0.06, (share - 0.5) * long);
                let size = Vec3::new(wide([here, there]) - 1.5, 0.12, long * 0.115);
                let color = self.seats[usize::from((index / 2) % 2 == 0 && row > 3)];
                kit.add(Piece::block(at, size, color).carried(middle, turned));
            }
            // The wall outside, with an arch in every second length.
            let out = Quat::from_rotation_y(-turn);
            let long = wide(self.rim) * 1.04;
            let wall = Vec3::new(long, high + 1.2 + self.down_m, 1.0);
            let foot = on(self.rim, turn, 0.0);
            let at = |up: f32, out_m: f32| Vec3::new(0.0, up, -out_m);
            let middle_m = (high + 1.2 - self.down_m) * 0.5;
            kit.add(Piece::block(at(middle_m, 0.2), wall, self.concrete).carried(foot, out));
            if high > self.to_m - 1.0 {
                let trim = Vec3::new(long, 0.8, 1.6);
                kit.add(Piece::block(at(high + 1.0, 0.2), trim, self.concrete).carried(foot, out));
            }
        }
    }

    /// The field: grass with white lines across it and its two ends painted.
    fn field(kit: &mut Kit, ends: [f32; 4]) {
        let (light, dark) = (paint([74, 128, 58]), paint([64, 114, 50]));
        let white = paint([232, 234, 226]);
        for band in 0..12_u8 {
            let from = -54.9 + f32::from(band) * 9.15;
            let color = match band {
                0 | 11 => ends,
                _ if band % 2 == 0 => light,
                _ => dark,
            };
            kit.slab([-24.4, 24.4], [-0.4, 0.3], [from, from + 9.15], color);
            if band > 0 {
                kit.slab([-24.4, 24.4], [0.3, 0.32], [from - 0.1, from + 0.1], white);
            }
        }
        for x in [-24.5, 24.5] {
            kit.slab([x - 0.2, x + 0.2], [-0.4, 0.33], [-55.1, 55.1], white);
        }
        for z in [-55.0_f32, 55.0] {
            kit.slab([-24.5, 24.5], [-0.4, 0.33], [z - 0.2, z + 0.2], white);
            // A goal, with two posts that go up beside its bar.
            let yellow = paint([232, 190, 40]);
            let back = z + z.signum() * 1.6;
            kit.add(Piece::bar(
                Vec3::new(0.0, 0.2, back),
                Vec3::new(0.0, 3.1, z),
                0.2,
                yellow,
            ));
            kit.slab([-2.9, 2.9], [3.0, 3.16], [z - 0.08, z + 0.08], yellow);
            for x in [-2.82, 2.82] {
                kit.post(Vec3::new(x, 3.1, z), 9.0, 0.14, yellow);
            }
        }
    }
}

/// The Memorial Coliseum of 1923: a bowl half in the ground with a row of arches across its east
/// end, and over the highest of them a torch.
pub(crate) fn coliseum() -> LandmarkModel {
    let concrete = paint([204, 190, 166]);
    let pale = paint([222, 210, 188]);
    let red = paint([146, 48, 42]);
    let mut kit = Kit::default();
    Bowl::field(&mut kit, red);
    let bowl = Bowl {
        field: [47.0, 92.0],
        rim: [113.0, 152.0],
        from_m: 0.9,
        to_m: 29.0,
        down_m: 4.0,
        concrete,
        seats: [red, paint([176, 74, 62])],
    };
    // Low before the arches, and up to the full height beside them.
    const ARCHES_M: f32 = 13.4;
    bowl.build(&mut kit, |turn| {
        let share = ((turn - 0.5) / 0.12).clamp(0.0, 1.0);
        ARCHES_M + (bowl.to_m - ARCHES_M) * share
    });
    // The arches: seven on each side of a great one.
    let z = -150.0;
    kit.slab(
        [-52.0, 52.0],
        [3.0, ARCHES_M + 0.1],
        [z - 9.0, z + 3.0],
        pale,
    );
    for x in [[-49.0, -7.0], [7.0, 49.0]] {
        for deep in [z - 3.0, z + 1.5] {
            let wall = Wall::new([x[0], deep], [x[1], deep]);
            let up = [ARCHES_M, ARCHES_M + 11.0];
            wall.arcade(&mut kit, up, 1.6, (7, 4.0, 6.0), concrete);
        }
        kit.slab(
            x,
            [ARCHES_M + 11.0, ARCHES_M + 12.6],
            [z - 3.4, z + 3.4],
            pale,
        );
    }
    let gate = Wall::new([-7.5, z - 4.0], [7.5, z - 4.0]);
    for wall in [gate, Wall::new([7.5, z + 4.0], [-7.5, z + 4.0])] {
        wall.with_doorway(
            &mut kit,
            [ARCHES_M, ARCHES_M + 20.0],
            4.0,
            (7.5, 7.0, 9.5),
            concrete,
        );
        for up in [14.6, 19.4] {
            wall.slab(
                &mut kit,
                [-0.4, 15.4],
                [ARCHES_M + up, ARCHES_M + up + 0.9],
                [-0.5, 0.5],
                pale,
            );
        }
    }
    let top = Vec3::new(0.0, ARCHES_M + 20.0, z);
    let bronze = paint([116, 88, 50]);
    kit.prism(8, top, 4.4, 2.6, 0.7, pale);
    kit.prism(8, top + Vec3::Y * 2.6, 1.6, 4.4, 1.25, bronze);
    kit.prism(12, top + Vec3::Y * 7.0, 3.6, 1.0, 1.15, bronze);
    for (wide, high, color, light) in [
        (2.4, 2.2, [240, 128, 32], [9.0, 3.0, 0.5]),
        (1.4, 3.2, [250, 206, 90], [11.0, 6.5, 1.5]),
    ] {
        let size = Vec3::new(wide, high, wide);
        let shape = PieceShape::Drum { top: 0.1 };
        let at = top + Vec3::Y * (8.0 + high * 0.5);
        kit.add(Piece::new(shape, at, size, paint(color)).glowing(light));
    }
    // The scoreboards over the arches' ends.
    for side in [-1.0_f32, 1.0] {
        let x = side * 62.0;
        kit.slab(
            [x - 9.0, x + 9.0],
            [30.0, 40.0],
            [z + 18.0, z + 19.4],
            paint([34, 36, 42]),
        );
        for leg in [-6.0, 6.0] {
            kit.post(Vec3::new(x + leg, 8.0, z + 18.7), 22.0, 0.8, concrete);
        }
    }
    kit.finish("coliseum")
}

/// The stadium in the Arroyo Seco in Pasadena, of 1922: a bowl the whole way round, with a long
/// gallery for the press over its west rim and masts of lamps.
pub(crate) fn rose_bowl() -> LandmarkModel {
    let concrete = paint([222, 218, 206]);
    let green = paint([52, 88, 66]);
    let red = paint([158, 40, 52]);
    let mut kit = Kit::default();
    Bowl::field(&mut kit, red);
    let bowl = Bowl {
        field: [46.0, 78.0],
        rim: [112.0, 134.0],
        from_m: 0.8,
        to_m: 20.5,
        down_m: 4.0,
        concrete,
        seats: [paint([66, 82, 118]), paint([88, 104, 138])],
    };
    bowl.build(&mut kit, |_| bowl.to_m);
    // The gallery stands on the west side: whoever looks out of the front sees south.
    for (row, out) in [(0.0, 0.0), (1.0, 2.6), (2.0, 5.2)] {
        let low = 22.0 + row * 3.6;
        let x = [108.0 + out, 124.0];
        kit.slab(x, [low, low + 0.5], [-52.0, 52.0], concrete);
        kit.slab(
            [x[0] + 0.6, 123.6],
            [low + 0.5, low + 3.6],
            [-51.0, 51.0],
            paint([58, 78, 90]),
        );
    }
    kit.slab([112.0, 125.0], [32.8, 33.6], [-53.0, 53.0], green);
    for index in 0..9_u8 {
        let z = -48.0 + f32::from(index) * 12.0;
        kit.slab([122.0, 124.4], [4.0, 22.0], [z - 0.8, z + 0.8], concrete);
    }
    let lamp = paint([236, 238, 232]);
    for turn in [0.7_f32, 1.25, 1.9, 2.45] {
        for side in [-1.0_f32, 1.0] {
            let at = Vec3::new(side * 117.0 * turn.sin(), 4.0, -139.0 * turn.cos());
            kit.post(at, 42.0, 0.9, green);
            let facing = Quat::from_rotation_y(-side * turn + PI);
            for row in 0..3_u8 {
                let bar = Vec3::new(0.0, 37.0 + f32::from(row) * 1.6, -0.6);
                let lamps = Piece::block(bar, Vec3::new(8.0, 1.1, 0.5), lamp);
                kit.add(lamps.glowing([6.0, 6.2, 6.4]).carried(at, facing));
            }
        }
    }
    kit.finish("bowl in Pasadena")
}
