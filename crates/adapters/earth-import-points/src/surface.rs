//! A surface over points: the highest in each of many squares.

use ow_math::{DVec3, Transform, Vec3};
use ow_port_models::{
    ModelData, ModelError, ModelLimits, ModelMaterial, ModelNode, ModelPrimitive,
};
use ow_port_render::{MaterialDesc, MeshData};
use std::collections::{BTreeMap, BTreeSet};

/// The most squares a surface may have.
const MOST_SQUARES: usize = 6_000_000;
/// The fewest squares a building has: fewer are a mistake of whoever sorted the
/// points, or a car.
const FEWEST: usize = 6;
/// How rough it is, 0 to 1, and its colour where the points have none, linear
/// red, green and blue.
const ROUGHNESS: f32 = 0.95;
const COLOR: [f32; 3] = [0.35, 0.33, 0.3];
/// How much darker walls are than what they hold up, which has the only colours
/// that were seen from the air.
const WALL: f32 = 0.8;
/// How wide the squares of the ground are, in metres: it is looked for that far
/// round a wall.
const GROUND_SQUARE_M: f64 = 10.0;

/// A square's column east and row south.
type At = (i32, i32);

#[derive(Debug, Clone, Copy)]
struct Square {
    high: f64,
    color: Option<[f32; 3]>,
}

/// The squares that have points in them.
pub(crate) struct Surface {
    side_m: f64,
    squares: BTreeMap<At, Square>,
    ground: BTreeMap<At, f64>,
}

fn square(at: DVec3, side_m: f64) -> At {
    let number = |it: f64| (it / side_m).floor().clamp(-1e9, 1e9) as i32;
    (number(at.x), number(at.z))
}

fn too_many() -> ModelError {
    ModelError::TooLarge("too many squares: take a smaller part of it or less detail".to_owned())
}

impl Surface {
    pub(crate) fn new(side_m: f64) -> Self {
        Self {
            side_m: side_m.clamp(0.1, 1_000.0),
            squares: BTreeMap::new(),
            ground: BTreeMap::new(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.squares.is_empty()
    }

    pub(crate) fn add(&mut self, at: DVec3, color: Option<[f32; 3]>) -> Result<(), ModelError> {
        let new = Square { high: at.y, color };
        let here = self.squares.entry(square(at, self.side_m)).or_insert(new);
        if at.y > here.high {
            *here = new;
        }
        if self.squares.len() > MOST_SQUARES {
            return Err(too_many());
        }
        Ok(())
    }

    pub(crate) fn add_ground(&mut self, at: DVec3) -> Result<(), ModelError> {
        let here = self.ground.entry(square(at, GROUND_SQUARE_M));
        let here = here.or_insert(at.y);
        *here = here.min(at.y);
        if self.ground.len() > MOST_SQUARES {
            return Err(too_many());
        }
        Ok(())
    }

    /// The squares that hang together, each lot for itself.
    fn lots(&self) -> Vec<Vec<At>> {
        let mut left: BTreeSet<At> = self.squares.keys().copied().collect();
        let mut lots = Vec::new();
        while let Some(first) = left.pop_first() {
            let mut lot = vec![first];
            let mut next = 0;
            while let Some((x, z)) = lot.get(next).copied() {
                next += 1;
                for beside in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
                    if left.remove(&beside) {
                        lot.push(beside);
                    }
                }
            }
            lot.sort_unstable();
            lots.push(lot);
        }
        lots
    }

    /// How high the ground is round a square, or round those beside it.
    fn ground_by(&self, at: At) -> Option<f64> {
        let middle = |it: i32| (f64::from(it) + 0.5) * self.side_m;
        let (x, z) = square(DVec3::new(middle(at.0), 0.0, middle(at.1)), GROUND_SQUARE_M);
        let round = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, z + j)));
        let round = round.filter_map(|at| self.ground.get(&at).copied());
        round.reduce(f64::min)
    }

    /// The mesh of some squares, each a flat top, with walls where one is beside
    /// a lower one or none. `foot` is where nothing is below.
    fn mesh(&self, lot: &[At], origin: DVec3, foot: impl Fn(At) -> f64) -> MeshData {
        let mut mesh = MeshData::default();
        // Corners of tops that are as high are one, which makes a flat roof cheap.
        let mut quad = |corners: [DVec3; 4], normal: Vec3, color: [f32; 3]| {
            let first = mesh.positions.len() as u32;
            for corner in corners {
                mesh.positions.push((corner - origin).as_vec3().to_array());
                mesh.normals.push(normal.to_array());
                mesh.colors.push([color[0], color[1], color[2], 1.0]);
            }
            let order = [0, 1, 2, 0, 2, 3].map(|it| first + it);
            mesh.indices.extend(order);
        };
        let edge = |it: i32| f64::from(it) * self.side_m;
        // Tops side by side in a row that are as high and as bright are one.
        let mut taken = BTreeSet::new();
        for (x, z) in lot.iter().copied() {
            let Some(here) = self.squares.get(&(x, z)).copied() else {
                continue;
            };
            let color = here.color.unwrap_or(COLOR);
            let high = here.high;
            if !taken.contains(&(x, z)) {
                let mut end = z;
                while let Some(next) = self.squares.get(&(x, end + 1))
                    && next.high == high
                    && next.color == here.color
                {
                    end += 1;
                    taken.insert((x, end));
                }
                let (w, e, n, s) = (edge(x), edge(x + 1), edge(z), edge(end + 1));
                quad(
                    [
                        DVec3::new(w, high, n),
                        DVec3::new(w, high, s),
                        DVec3::new(e, high, s),
                        DVec3::new(e, high, n),
                    ],
                    Vec3::Y,
                    color,
                );
            }
            let (w, e, n, s) = (edge(x), edge(x + 1), edge(z), edge(z + 1));
            let walls = [
                ((x - 1, z), [(w, n), (w, s)], -Vec3::X),
                ((x + 1, z), [(e, s), (e, n)], Vec3::X),
                ((x, z - 1), [(e, n), (w, n)], -Vec3::Z),
                ((x, z + 1), [(w, s), (e, s)], Vec3::Z),
            ];
            for (beside, [from, to], normal) in walls {
                let low = self
                    .squares
                    .get(&beside)
                    .map_or_else(|| foot((x, z)), |it| it.high);
                if low < high {
                    quad(
                        [
                            DVec3::new(from.0, low, from.1),
                            DVec3::new(to.0, low, to.1),
                            DVec3::new(to.0, high, to.1),
                            DVec3::new(from.0, high, from.1),
                        ],
                        normal,
                        color.map(|it| it * WALL),
                    );
                }
            }
        }
        mesh
    }

    /// Takes out of each square what is less than the steps that roofs are
    /// measured in, so that a flat one is flat.
    fn settle(&mut self) {
        let step = (self.side_m * 0.25).clamp(0.1, 0.5);
        for square in self.squares.values_mut() {
            square.high = (square.high / step).round() * step;
            // And of colours what nobody sees.
            square.color = square
                .color
                .map(|color| color.map(|it| (it * 24.0).round() / 24.0));
        }
    }

    fn model(
        meshes: Vec<(DVec3, MeshData)>,
        limits: &ModelLimits,
    ) -> Result<ModelData, ModelError> {
        let mut model = ModelData {
            materials: vec![ModelMaterial {
                desc: MaterialDesc {
                    roughness: ROUGHNESS,
                    ..MaterialDesc::default()
                },
                ..ModelMaterial::default()
            }],
            ..ModelData::default()
        };
        let (mut vertices, mut indices) = (0, 0);
        for (number, (at, mesh)) in meshes.into_iter().enumerate() {
            vertices += mesh.positions.len();
            indices += mesh.indices.len();
            if vertices > limits.max_vertices
                || indices > limits.max_indices()
                || number >= limits.max_nodes
            {
                return Err(ModelError::TooLarge(format!(
                    "more than {} corners: take a smaller part of it or less detail",
                    limits.max_vertices
                )));
            }
            if mesh.validate().is_err() {
                continue;
            }
            model.nodes.push(ModelNode {
                name: format!("building {}", number + 1),
                local_transform: Transform {
                    translation: at,
                    ..Transform::IDENTITY
                },
                primitives: vec![ModelPrimitive {
                    mesh,
                    material: Some(0),
                    ..ModelPrimitive::default()
                }],
                ..ModelNode::default()
            });
        }
        if model.nodes.is_empty() {
            return Err(ModelError::Malformed(
                "there is nothing in it, or not in that part".to_owned(),
            ));
        }
        Ok(model)
    }

    fn origin(&self, lot: &[At]) -> DVec3 {
        let first = lot.first().copied().unwrap_or_default();
        let high = self.squares.get(&first).map_or(0.0, |it| it.high);
        DVec3::new(
            f64::from(first.0) * self.side_m,
            high,
            f64::from(first.1) * self.side_m,
        )
    }

    /// A thing for each lot of squares, which are buildings.
    pub(crate) fn things(mut self, limits: &ModelLimits) -> Result<ModelData, ModelError> {
        self.settle();
        let mut meshes = Vec::new();
        for lot in self.lots() {
            if lot.len() < FEWEST {
                continue;
            }
            let lowest = lot.iter().filter_map(|at| self.squares.get(at));
            let lowest = lowest.map(|it| it.high).fold(f64::INFINITY, f64::min);
            // All of it goes down to one foot, which lies on the ground.
            let foot = lot.iter().filter_map(|at| self.ground_by(*at));
            let foot = foot.fold(lowest, f64::min);
            let origin = self.origin(&lot);
            meshes.push((origin, self.mesh(&lot, origin, |_| foot)));
        }
        Self::model(meshes, limits)
    }

    /// All squares as one thing.
    pub(crate) fn whole(mut self, limits: &ModelLimits) -> Result<ModelData, ModelError> {
        self.settle();
        let lot: Vec<At> = self.squares.keys().copied().collect();
        let origin = self.origin(&lot);
        let lowest = self.squares.values().map(|it| it.high);
        let lowest = lowest.fold(f64::INFINITY, f64::min);
        let mesh = self.mesh(&lot, origin, |_| lowest);
        Self::model(vec![(origin, mesh)], limits)
    }
}
