//! Pacific Palisades as it was before January 2025: the Business Block in
//! the village, and Will Rogers' ranch house above it. Both burned in the
//! fire of that month.

use crate::kit::{Kit, Opening, Wall, paint};
use ow_assembly::PieceShape;
use ow_math::Vec3;
use ow_runtime::LandmarkModel;

/// The Business Block's outline as the map has it, from the left end of its
/// long front, in metres: X along the front and Z back from it.
const BLOCK: [[f32; 2]; 9] = [
    [-36.2, -13.7],
    [-26.6, -13.5],
    [-26.3, -4.7],
    [29.6, -4.4],
    [29.8, 5.6],
    [34.4, 5.6],
    [34.6, 14.8],
    [-5.5, 41.1],
    [-39.9, -11.3],
];

/// The Business Block of 1924, in the Spanish style: two storeys round
/// three streets, shops behind round arches below, small windows above,
/// tiled roofs and a tower at each end of the front.
pub(crate) fn business_block() -> LandmarkModel {
    const DOWN_M: f32 = -2.0;
    const WALLS_M: f32 = 8.4;
    let wall_color = paint([232, 196, 176]);
    let trim = paint([244, 228, 210]);
    let tile = paint([172, 84, 54]);
    let dark = paint([74, 52, 40]);
    let green = paint([52, 96, 74]);
    let flat = paint([150, 142, 132]);
    let mut kit = Kit::default();
    kit.fill(&BLOCK, [DOWN_M, WALLS_M - 0.4], wall_color);
    kit.fill(&BLOCK, [WALLS_M - 0.4, WALLS_M - 0.3], flat);
    let arch = Opening {
        wide: 3.0,
        high: 2.3,
        arched: true,
        frame: trim,
        lit: true,
    };
    let above = Opening {
        wide: 0.95,
        high: 1.45,
        arched: false,
        frame: dark,
        lit: true,
    };
    for wall in Wall::round(&BLOCK) {
        let long = wall.long;
        wall.slab(
            &mut kit,
            [-0.1, long + 0.1],
            [DOWN_M, WALLS_M + 0.3],
            [-0.9, 0.0],
            wall_color,
        );
        wall.slab(&mut kit, [-0.1, long + 0.1], [4.35, 4.6], [0.0, 0.14], trim);
        // A strip of tiled roof along the top, sloping out to the street.
        wall.shape(
            &mut kit,
            PieceShape::Gable { ridge: 1.0 },
            [-0.4, long + 0.4],
            [WALLS_M, WALLS_M + 1.15],
            [-2.6, 0.7],
            tile,
        );
        if long < 3.5 {
            continue;
        }
        let ends = [0.4, long - 0.4];
        let arches = ((ends[1] - ends[0]) / 3.9).max(1.0) as u16;
        wall.openings(&mut kit, ends, 0.15, arches, &arch);
        wall.openings(&mut kit, ends, 5.4, arches * 2, &above);
        let step = (ends[1] - ends[0]) / f32::from(arches);
        for shop in 0..arches {
            let at = ends[0] + step * (f32::from(shop) + 0.5);
            wall.slab(
                &mut kit,
                [at - 1.5, at + 1.5],
                [2.35, 2.5],
                [0.0, 1.0],
                green,
            );
        }
    }
    // The towers, a storey higher, under roofs that come to a point.
    for (x, z, half) in [(-31.6, -9.0, 4.6), (29.6, 1.0, 4.9)] {
        let (xs, zs) = ([x - half, x + half], [z - half, z + half]);
        let high = WALLS_M + 3.4;
        kit.slab(xs, [WALLS_M - 0.5, high], zs, wall_color);
        for wall in Wall::of_box(xs, zs) {
            let small = Opening {
                wide: 0.9,
                high: 1.1,
                arched: true,
                ..above
            };
            wall.openings(&mut kit, [1.2, wall.long - 1.2], WALLS_M + 1.0, 3, &small);
            wall.slab(
                &mut kit,
                [-0.1, wall.long + 0.1],
                [high - 0.3, high],
                [0.0, 0.2],
                trim,
            );
        }
        kit.prism(4, Vec3::new(x, high, z), half * 2.0 + 1.3, 2.4, 0.0, tile);
        kit.post(Vec3::new(x, high + 2.2, z), 1.1, 0.1, dark);
    }
    kit.finish("business block")
}

/// Will Rogers' ranch house: two long wings of pale boards under shingled
/// roofs, joined by a covered way, with a porch along the front looking
/// over the lawn.
pub(crate) fn ranch_house() -> LandmarkModel {
    /// The ground falls away under the house by this much, in metres.
    const DOWN_M: f32 = -3.4;
    let boards = paint([222, 214, 194]);
    let batten = paint([204, 195, 174]);
    let shingle = paint([104, 84, 66]);
    let green = paint([70, 96, 74]);
    let stone = paint([148, 138, 122]);
    let wood = paint([120, 92, 66]);
    let mut kit = Kit::default();
    let window = Opening {
        wide: 1.2,
        high: 1.3,
        arched: false,
        frame: green,
        lit: true,
    };
    // Each wing with how high its walls and its ridge are.
    for (x, z, walls, ridge, floors) in [
        ([2.9, 24.0], [-6.2, 7.3], 5.2, 8.2, 2_u8),
        ([-22.2, -4.4], [-3.6, 7.3], 3.3, 6.0, 1),
    ] {
        kit.slab(x, [DOWN_M, 0.2], z, stone);
        kit.slab(x, [0.2, walls], z, boards);
        kit.shape(
            PieceShape::Gable { ridge: 1.0 },
            [x[0] - 0.7, x[1] + 0.7],
            [walls, ridge],
            [z[0] - 0.8, z[1] + 0.8],
            shingle,
        );
        for wall in Wall::of_box(x, z) {
            let count = (wall.long / 3.4) as u16;
            for floor in 0..floors {
                let sill = 1.1 + f32::from(floor) * 2.4;
                wall.openings(&mut kit, [0.6, wall.long - 0.6], sill, count, &window);
            }
            let battens = (wall.long / 0.6) as u16;
            for index in 0..=battens {
                let at = f32::from(index) * wall.long / f32::from(battens.max(1));
                wall.slab(
                    &mut kit,
                    [at - 0.03, at + 0.03],
                    [0.2, walls],
                    [0.0, 0.025],
                    batten,
                );
            }
        }
        // The porch along the front.
        let front = z[0] - 2.6;
        kit.slab(x, [DOWN_M, 0.15], [front, z[0]], stone);
        kit.slab(
            [x[0] - 0.4, x[1] + 0.4],
            [2.75, 2.9],
            [front - 0.4, z[0]],
            shingle,
        );
        let posts = ((x[1] - x[0]) / 3.0) as u16;
        for post in 0..=posts {
            let at = x[0] + 0.15 + f32::from(post) * (x[1] - x[0] - 0.3) / f32::from(posts);
            kit.slab(
                [at - 0.08, at + 0.08],
                [0.15, 2.75],
                [front, front + 0.16],
                wood,
            );
        }
    }
    // The covered way between them.
    kit.slab([-4.4, 2.9], [DOWN_M, 0.15], [1.4, 7.8], stone);
    kit.slab([-4.4, 2.9], [0.15, 2.9], [7.2, 7.4], boards);
    kit.shape(
        PieceShape::Gable { ridge: 1.0 },
        [-5.4, 3.9],
        [2.9, 4.6],
        [0.8, 8.4],
        shingle,
    );
    for x in [-4.2, -1.9, 0.4, 2.7] {
        kit.slab([x - 0.1, x + 0.1], [0.15, 2.9], [1.5, 1.7], wood);
    }
    // A chimney of field stone at each end.
    for (x, high) in [(24.5, 9.2), (-22.7, 7.0)] {
        kit.slab([x - 0.55, x + 0.55], [DOWN_M, high], [0.2, 1.8], stone);
        kit.slab([x - 0.65, x + 0.65], [high, high + 0.2], [0.1, 1.9], stone);
    }
    kit.finish("ranch house")
}
