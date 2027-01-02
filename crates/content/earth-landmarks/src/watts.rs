//! The towers that one man built by his house in Watts from 1921 to 1954, out of steel, wire,
//! mortar and whatever coloured pieces he found.

use crate::kit::{Kit, Wall, paint};
use ow_assembly::Piece;
use ow_math::Vec3;
use ow_runtime::LandmarkModel;
use std::f32::consts::TAU;

/// The colours of the glass, tile and shell in the mortar.
const SHARDS: [[u8; 3]; 7] = [
    [38, 104, 96],
    [196, 84, 48],
    [42, 84, 150],
    [222, 178, 70],
    [226, 222, 206],
    [124, 52, 60],
    [92, 148, 84],
];

/// An open spire at a place: ribs that lean in to a point, tied by rings, round a thin middle.
fn spire(kit: &mut Kit, at: Vec3, high: f32, half: f32, sides: u8) {
    let mortar = paint([158, 140, 118]);
    let pale = paint([190, 172, 146]);
    // It narrows quickly at first, then slowly.
    let wide = |up: f32| half * (1.0 - up / high).powf(0.8) + 0.06;
    let on = |side: u8, up: f32| {
        let turn = TAU * f32::from(side) / f32::from(sides);
        at + Vec3::new(wide(up) * turn.sin(), up, wide(up) * turn.cos())
    };
    let rings = (high / 1.7).round().max(3.0) as u8;
    let up = |ring: u8| high * 0.97 * f32::from(ring) / f32::from(rings);
    for ring in 0..rings {
        let (low, top) = (up(ring), up(ring + 1));
        let thick = 0.17 - 0.1 * low / high;
        for side in 0..sides {
            kit.add(Piece::bar(on(side, low), on(side, top), thick, mortar));
            if ring > 0 {
                let color = if ring % 3 == 0 {
                    paint(SHARDS[usize::from((ring + side) % 7)])
                } else {
                    pale
                };
                kit.add(Piece::bar(
                    on(side, low),
                    on((side + 1) % sides, low),
                    thick * 0.8,
                    color,
                ));
            }
            // Spokes to the middle on every second ring.
            if ring % 2 == 1 && side % 2 == 0 {
                let middle = at + Vec3::Y * low;
                kit.add(Piece::bar(middle, on(side, low), thick * 0.6, mortar));
            }
        }
    }
    kit.post(at, high, 0.16, mortar);
    for (row, share) in [0.9, 0.95, 1.0].into_iter().enumerate() {
        let size = 0.5 - row as f32 * 0.12;
        let middle = at + Vec3::Y * (high * share);
        let ball = paint(SHARDS[row * 2]);
        kit.add(Piece::drum(middle, Vec3::splat(size), 0.6, ball));
    }
}

/// The whole of it on its lot, which comes to a point like the bow of a ship.
pub(crate) fn towers() -> LandmarkModel {
    let mortar = paint([176, 158, 134]);
    let red = paint([150, 84, 62]);
    let mut kit = Kit::default();
    let lot = [
        [-22.0, -7.5],
        [16.0, -7.5],
        [23.0, 0.5],
        [16.0, 7.5],
        [-22.0, 7.5],
    ];
    kit.fill(&lot, [-0.6, 0.12], red);
    for (side, wall) in Wall::round(&lot).into_iter().enumerate() {
        // One way in, at the blunt end.
        let gate = (side == 4).then_some([6.0, 8.6]);
        let count = (wall.long / 1.3).round() as u8;
        for panel in 0..count {
            let step = wall.long / f32::from(count);
            let from = f32::from(panel) * step;
            if gate.is_some_and(|gate| from + step > gate[0] && from < gate[1]) {
                continue;
            }
            let high = 2.2 + 0.3 * f32::from(panel % 2);
            wall.slab(
                &mut kit,
                [from, from + step],
                [-0.6, high],
                [-0.22, 0.0],
                mortar,
            );
            // Patterns pressed into both of its sides.
            for shard in 0..4_u8 {
                let number = usize::from(panel * 3 + shard * 5) + side;
                let color = paint(SHARDS[number % SHARDS.len()]);
                let along = from + step * (0.28 + 0.44 * f32::from(shard % 2));
                let up = 0.5 + 0.75 * f32::from(shard / 2);
                let size = 0.17 + 0.03 * f32::from((panel + shard) % 3);
                wall.slab(
                    &mut kit,
                    [along - size, along + size],
                    [up, up + size * 2.2],
                    [-0.27, 0.05],
                    color,
                );
            }
        }
    }
    // The three great ones, and smaller ones between them.
    spire(&mut kit, Vec3::new(-7.5, 0.1, 0.4), 30.3, 2.6, 12);
    spire(&mut kit, Vec3::new(0.5, 0.1, -1.2), 29.6, 2.5, 12);
    spire(&mut kit, Vec3::new(7.6, 0.1, 0.8), 17.0, 2.0, 10);
    for (x, z, high, half) in [
        (-14.0, -3.0, 9.5, 1.1),
        (-15.5, 3.4, 7.0, 1.0),
        (12.6, -2.6, 8.4, 1.0),
        (13.2, 3.2, 6.2, 0.9),
        (18.2, 0.4, 7.6, 0.9),
        (-3.6, 4.9, 5.4, 0.7),
    ] {
        spire(&mut kit, Vec3::new(x, 0.1, z), high, half, 8);
    }
    // Arches from each great tower to the next, as he climbed about on.
    for (from, to, up) in [
        (Vec3::new(-7.5, 0.0, 0.4), Vec3::new(0.5, 0.0, -1.2), 8.0),
        (Vec3::new(-7.5, 0.0, 0.4), Vec3::new(0.5, 0.0, -1.2), 14.0),
        (Vec3::new(0.5, 0.0, -1.2), Vec3::new(7.6, 0.0, 0.8), 6.5),
        (Vec3::new(7.6, 0.0, 0.8), Vec3::new(12.6, 0.0, -2.6), 5.0),
        (Vec3::new(-14.0, 0.0, -3.0), Vec3::new(-7.5, 0.0, 0.4), 5.5),
    ] {
        const STEPS: u8 = 8;
        let on = |step: u8| {
            let share = f32::from(step) / f32::from(STEPS);
            from.lerp(to, share) + Vec3::Y * (up + 5.2 * share * (1.0 - share))
        };
        for step in 0..STEPS {
            kit.add(Piece::bar(on(step), on(step + 1), 0.15, mortar));
        }
    }
    // The little house with the open roof, where one sits.
    for side in 0..10_u8 {
        let turn = TAU * f32::from(side) / 10.0;
        let foot = Vec3::new(-18.2 + 1.9 * turn.sin(), 0.1, 1.9 * turn.cos());
        let top = Vec3::new(-18.2, 5.2, 0.0);
        let eaves = foot + Vec3::Y * 2.5;
        kit.add(Piece::bar(foot, eaves, 0.16, mortar));
        kit.add(Piece::bar(eaves, top, 0.1, mortar));
    }
    kit.post(Vec3::new(-18.2, 0.1, 0.0), 11.5, 0.12, mortar);
    kit.finish("towers in Watts")
}
