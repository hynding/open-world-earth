//! Going through a scene and making a model of what is to be seen in it.

use crate::files::Folder;
use crate::looks::Looks;
use crate::shapes::{self, Shape};
use crate::{refused, values};
use openusd::usd::{Prim, PrimPredicate, Stage};
use ow_math::polygon::triangulate_around;
use ow_math::{DQuat, DVec3, Transform, Vec3};
use ow_port_codec::CodecPort;
use ow_port_import::{ImportAsk, Imported};
use ow_port_models::{ModelData, ModelError, ModelLimits, ModelNode, ModelPrimitive};
use ow_port_render::MeshData;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// How long a unit of a scene is that does not say, in metres.
const USUAL_UNIT_M: f64 = 0.01;
/// The most things in a scene, and how deep they may be in each other.
const MOST_PRIMS: usize = 500_000;
const DEEPEST: usize = 200;
/// What is there to be seen and is not taken.
const LEFT_OUT: [&str; 8] = [
    "PointInstancer",
    "Points",
    "BasisCurves",
    "NurbsPatch",
    "NurbsCurves",
    "Volume",
    "Capsule",
    "Plane",
];

/// Where something is: what its axes and its origin are in the scene.
#[derive(Debug, Clone, Copy)]
struct Stands {
    axes: [DVec3; 3],
    at: DVec3,
}

impl Stands {
    const HERE: Self = Self {
        axes: [DVec3::X, DVec3::Y, DVec3::Z],
        at: DVec3::ZERO,
    };

    fn direction(&self, along: DVec3) -> DVec3 {
        let [x, y, z] = self.axes;
        x * along.x + y * along.y + z * along.z
    }

    fn point(&self, at: DVec3) -> DVec3 {
        self.at + self.direction(at)
    }

    /// Where what stands on this one so is.
    fn then(&self, on: &Self) -> Self {
        Self {
            axes: on.axes.map(|axis| self.direction(axis)),
            at: self.point(on.at),
        }
    }

    fn is_mirrored(&self) -> bool {
        let [x, y, z] = self.axes;
        x.cross(y).dot(z) < 0.0
    }

    fn normal(&self, normal: DVec3) -> Vec3 {
        let [x, y, z] = self.axes;
        let turned = y.cross(z) * normal.x + z.cross(x) * normal.y + x.cross(y) * normal.z;
        let turned = if self.is_mirrored() { -turned } else { turned };
        turned.normalize_or(DVec3::Y).as_vec3()
    }

    fn turned(by: DQuat) -> Self {
        Self {
            axes: [DVec3::X, DVec3::Y, DVec3::Z].map(|axis| by.rotate(axis)),
            at: DVec3::ZERO,
        }
    }

    /// What takes back what this does, if anything can.
    fn back(&self) -> Option<Self> {
        let [x, y, z] = self.axes;
        let volume = x.cross(y).dot(z);
        if !volume.is_finite() || volume.abs() < 1e-30 {
            return None;
        }
        // The rows of what takes the axes back.
        let rows = [y.cross(z), z.cross(x), x.cross(y)].map(|it| it * (1.0 / volume));
        let axes = [
            DVec3::new(rows[0].x, rows[1].x, rows[2].x),
            DVec3::new(rows[0].y, rows[1].y, rows[2].y),
            DVec3::new(rows[0].z, rows[1].z, rows[2].z),
        ];
        let mut back = Self {
            axes,
            at: DVec3::ZERO,
        };
        back.at = -back.direction(self.at);
        Some(back)
    }
}

/// A turn round one of the axes, in degrees.
fn round(axis: char, degrees: f64) -> Stands {
    let axis = match axis {
        'X' => DVec3::X,
        'Y' => DVec3::Y,
        _ => DVec3::Z,
    };
    let (sin, cos) = (degrees.to_radians() * 0.5).sin_cos();
    Stands::turned(DQuat::from_xyzw(
        axis.x * sin,
        axis.y * sin,
        axis.z * sin,
        cos,
    ))
}

/// What one of the steps that put a thing in its place does.
fn step(prim: &Prim, name: &str) -> Option<Stands> {
    let value = values::of(prim, name)?;
    let kind = name.strip_prefix("xformOp:")?;
    let kind = kind.split(':').next().unwrap_or_default();
    if let Some(order) = kind.strip_prefix("rotate") {
        if let [axis] = order.chars().collect::<Vec<_>>().as_slice() {
            return Some(round(*axis, values::number(&value)?));
        }
        // The first of the three is done first, and is so the innermost.
        let [x, y, z] = values::three(&value)?;
        let turns = order.chars().rev().map(|axis| {
            let degrees = match axis {
                'X' => x,
                'Y' => y,
                _ => z,
            };
            round(axis, degrees)
        });
        return Some(turns.fold(Stands::HERE, |all, turn| all.then(&turn)));
    }
    match kind {
        "translate" => Some(Stands {
            at: DVec3::from_array(values::three(&value)?),
            ..Stands::HERE
        }),
        "scale" => {
            let [x, y, z] = values::three(&value)?;
            Some(Stands {
                axes: [DVec3::X * x, DVec3::Y * y, DVec3::Z * z],
                at: DVec3::ZERO,
            })
        }
        "orient" => {
            let [x, y, z, w] = values::turn(&value)?;
            let long = (x * x + y * y + z * z + w * w).sqrt();
            let turn = DQuat::from_xyzw(x / long, y / long, z / long, w / long);
            (long > 1e-12).then(|| Stands::turned(turn))
        }
        "transform" => {
            let all = values::sixteen(&value)?;
            let row = |at: usize| match all.get(at..at + 3) {
                Some([x, y, z]) => DVec3::new(*x, *y, *z),
                _ => DVec3::ZERO,
            };
            Some(Stands {
                axes: [row(0), row(4), row(8)],
                at: row(12),
            })
        }
        _ => None,
    }
}

/// Where a thing is on the one it is on, and whether it is rather where the
/// scene begins.
fn local(prim: &Prim) -> (Stands, bool) {
    let order = values::of(prim, "xformOpOrder").map(|it| values::words(&it));
    let mut stands = Stands::HERE;
    let mut is_apart = false;
    for name in order.unwrap_or_default() {
        if name == "!resetXformStack!" {
            (stands, is_apart) = (Stands::HERE, true);
            continue;
        }
        let (name, is_back) = match name.strip_prefix("!invert!") {
            Some(name) => (name, true),
            None => (name.as_str(), false),
        };
        let step = step(prim, name);
        let step = if is_back {
            step.and_then(|it| it.back())
        } else {
            step
        };
        if let Some(step) = step {
            stands = stands.then(&step);
        }
    }
    (stands, is_apart)
}

/// What a corner of a mesh has that makes it one with another: its point, and
/// the bits of what is known of it.
type Same = (usize, [u32; 3], [u32; 2], [u32; 3]);

/// Makes the mesh of some faces of a shape, or of all. `to` takes a point of the
/// shape to where it is in the model and `foot` is the origin of the mesh there.
fn mesh_of(
    shape: &Shape,
    faces: Option<&BTreeSet<usize>>,
    to: &Stands,
    foot: DVec3,
    limits: &ModelLimits,
) -> Result<MeshData, ModelError> {
    let is_turned = shape.is_left_handed != to.is_mirrored();
    let place = |corner: usize| {
        let point = shape
            .corners
            .get(corner)
            .and_then(|it| shape.points.get(*it));
        point.copied().unwrap_or(DVec3::ZERO)
    };
    // Normals where the shape has none: of each face, and for a smooth one of
    // all the faces that meet at a point.
    let mut flat = Vec::with_capacity(shape.counts.len());
    let mut smooth = vec![
        DVec3::ZERO;
        if shape.is_smooth {
            shape.points.len()
        } else {
            0
        }
    ];
    let mut first = 0;
    for count in &shape.counts {
        let start = place(first);
        let pairs = (1..count.saturating_sub(1)).map(|it| (first + it, first + it + 1));
        let normal = pairs.fold(DVec3::ZERO, |sum, (a, b)| {
            sum + (place(a) - start).cross(place(b) - start)
        });
        let normal = if shape.is_left_handed {
            -normal
        } else {
            normal
        };
        flat.push(normal);
        for corner in first..first + count {
            let point = shape.corners.get(corner).copied();
            if let Some(slot) = point.and_then(|it| smooth.get_mut(it)) {
                *slot += normal;
            }
        }
        first += count;
    }

    let mut mesh = MeshData::default();
    let mut known: HashMap<Same, u32> = HashMap::new();
    let (has_uvs, has_colors) = (
        !shape.uvs.values.is_empty(),
        !shape.colors.values.is_empty(),
    );
    let mut first = 0;
    for (face, count) in shape.counts.iter().enumerate() {
        let corners = first..first + count;
        first += count;
        if *count < 3 || faces.is_some_and(|faces| !faces.contains(&face)) {
            continue;
        }
        let own = flat.get(face).copied().unwrap_or(DVec3::Y);
        let triangles = if *count <= 4 {
            (1..count - 1).map(|it| [0, it, it + 1]).collect()
        } else {
            let normal = own.normalize_or(DVec3::Y);
            let normal = if shape.is_left_handed {
                -normal
            } else {
                normal
            };
            let level = if normal.y.abs() < 0.9 {
                DVec3::Y
            } else {
                DVec3::X
            };
            let right = level.cross(normal).normalize_or(DVec3::X);
            let up = normal.cross(right);
            let ring: Vec<(f64, f64)> = (corners.clone())
                .map(|it| (place(it).dot(right), place(it).dot(up)))
                .collect();
            triangulate_around(&[&ring])
        };
        for triangle in triangles {
            let order = if is_turned {
                [triangle[0], triangle[2], triangle[1]]
            } else {
                triangle
            };
            for corner in order.map(|it| corners.start + it) {
                let point = shape.corners.get(corner).copied().unwrap_or(0);
                let normal = shape.normals.at(corner).unwrap_or_else(|| {
                    let round = smooth.get(point).copied();
                    round.filter(|it| it.length() > 0.0).unwrap_or(own)
                });
                let normal = to.normal(normal).to_array();
                let uv = shape.uvs.at(corner).unwrap_or_default();
                let color = shape.colors.at(corner).unwrap_or([1.0; 3]);
                let same: Same = (
                    point,
                    normal.map(f32::to_bits),
                    uv.map(f32::to_bits),
                    color.map(f32::to_bits),
                );
                let next = mesh.positions.len() as u32;
                let index = *known.entry(same).or_insert(next);
                if index == next {
                    if mesh.positions.len() >= limits.max_vertices {
                        return Err(ModelError::TooLarge(format!(
                            "more than {} corners",
                            limits.max_vertices
                        )));
                    }
                    let at = to.point(place(corner)) - foot;
                    mesh.positions.push(at.as_vec3().to_array());
                    mesh.normals.push(normal);
                    if has_uvs {
                        mesh.uvs.push(uv);
                    }
                    if has_colors {
                        let [r, g, b] = color;
                        mesh.colors.push([r, g, b, 1.0]);
                    }
                }
                mesh.indices.push(index);
            }
        }
    }
    Ok(mesh)
}

/// The parts of a mesh that have materials of their own.
fn subsets(prim: &Prim) -> Vec<(Prim, BTreeSet<usize>)> {
    let children = prim.filtered_children(PrimPredicate::DEFAULT_PROXIES);
    let children = children.unwrap_or_default().into_iter();
    children
        .filter(|it| {
            it.type_name()
                .ok()
                .flatten()
                .is_some_and(|it| it == "GeomSubset")
        })
        .filter(|it| {
            let family = values::of(it, "familyName").and_then(|it| values::word(&it));
            family.is_none_or(|it| it == "materialBind" || it.is_empty())
        })
        .filter_map(|it| {
            let faces = values::wholes(&values::of(&it, "indices")?);
            let faces = faces.into_iter().filter_map(|it| usize::try_from(it).ok());
            Some((it, faces.collect()))
        })
        .collect()
}

/// Makes a model of a scene.
pub(crate) fn read(
    stage: &Stage,
    folder: &Folder,
    pictures: &dyn CodecPort,
    ask: &ImportAsk,
) -> Result<Imported, ModelError> {
    let unit = values::about(stage, "metersPerUnit").and_then(|it| values::number(&it));
    let unit = unit.filter(|it| *it > 0.0).unwrap_or(USUAL_UNIT_M);
    let up = values::about(stage, "upAxis").and_then(|it| values::word(&it));
    // Y is up here, and +Z stays what it was where it is so there too.
    let whole = Stands {
        axes: if up.as_deref() == Some("Z") {
            [DVec3::X * unit, DVec3::Z * -unit, DVec3::Y * unit]
        } else {
            [DVec3::X * unit, DVec3::Y * unit, DVec3::Z * unit]
        },
        at: DVec3::ZERO,
    };
    let limits = ask.limits;
    let mut looks = Looks {
        stage,
        folder,
        pictures,
        limits,
        known: BTreeMap::new(),
        textures: BTreeMap::new(),
        notes: Vec::new(),
    };
    let mut model = ModelData::default();
    let mut left_out: BTreeMap<String, usize> = BTreeMap::new();
    let (mut vertices, mut indices, mut prims) = (0, 0, 0_usize);
    let roots = stage.prim("/").map_err(|error| refused(error.into()))?;
    let roots = roots.filtered_children(PrimPredicate::DEFAULT_PROXIES);
    let mut waiting: Vec<(Prim, Stands, usize)> = (roots.map_err(refused)?.into_iter())
        .map(|prim| (prim, whole, 0))
        .collect();
    waiting.reverse();
    while let Some((prim, on, depth)) = waiting.pop() {
        prims += 1;
        if prims > MOST_PRIMS || depth > DEEPEST {
            return Err(ModelError::TooLarge(
                "too many things in it, or too deep in each other".to_owned(),
            ));
        }
        let word = |name: &str| values::of(&prim, name).and_then(|it| values::word(&it));
        let purpose = word("purpose").unwrap_or_default();
        if word("visibility").is_some_and(|it| it == "invisible")
            || matches!(purpose.as_str(), "guide" | "proxy")
        {
            continue;
        }
        let kind = prim.type_name().ok().flatten();
        let kind = kind.map(|it| it.to_string()).unwrap_or_default();
        if matches!(kind.as_str(), "Material" | "Shader" | "GeomSubset") {
            continue;
        }
        if LEFT_OUT.contains(&kind.as_str()) {
            *left_out.entry(kind).or_default() += 1;
            continue;
        }
        let (own, is_apart) = local(&prim);
        let here = if is_apart { whole } else { on }.then(&own);
        let shape = if kind == "Mesh" {
            shapes::mesh(&prim)
        } else {
            shapes::solid(&prim, &kind)
        };
        if let Some(shape) = shape.filter(|_| here.at.is_finite()) {
            let first = shape.corners.first().and_then(|it| shape.points.get(*it));
            let foot = here.point(first.copied().unwrap_or(DVec3::ZERO));
            let parts = subsets(&prim);
            let mut pieces = Vec::new();
            let mut taken = BTreeSet::new();
            let mut lots: Vec<(Prim, Option<BTreeSet<usize>>)> = Vec::new();
            for (part, faces) in parts {
                let own: BTreeSet<usize> = faces.difference(&taken).copied().collect();
                taken.extend(&own);
                lots.push((part, Some(own)));
            }
            let rest = (0..shape.counts.len()).filter(|it| !taken.contains(it));
            let rest = (!taken.is_empty()).then(|| rest.collect::<BTreeSet<usize>>());
            lots.push((prim.clone(), rest));
            for (bound, faces) in lots {
                let mesh = mesh_of(&shape, faces.as_ref(), &here, foot, &limits)?;
                if mesh.indices.is_empty() || mesh.validate().is_err() {
                    continue;
                }
                vertices += mesh.positions.len();
                indices += mesh.indices.len();
                if vertices > limits.max_vertices || indices > limits.max_indices() {
                    return Err(ModelError::TooLarge(format!(
                        "more than {} corners",
                        limits.max_vertices
                    )));
                }
                let material = looks.of(&bound, shape.is_double_sided, &mut model)?;
                pieces.push(ModelPrimitive {
                    mesh,
                    bones: None,
                    material,
                });
            }
            if !pieces.is_empty() {
                if model.nodes.len() >= limits.max_nodes {
                    return Err(ModelError::TooLarge("too many things in it".to_owned()));
                }
                model.nodes.push(ModelNode {
                    name: prim.path().name().unwrap_or_default().to_owned(),
                    parent: (!model.nodes.is_empty()).then_some(0),
                    local_transform: Transform {
                        translation: foot,
                        ..Transform::IDENTITY
                    },
                    primitives: pieces,
                    skin: None,
                });
            }
        }
        let children = prim.filtered_children(PrimPredicate::DEFAULT_PROXIES);
        let children = children.unwrap_or_default().into_iter().rev();
        waiting.extend(children.map(|child| (child, here, depth + 1)));
    }
    if model.nodes.is_empty() {
        return Err(ModelError::Malformed(
            "there is no mesh in it that is to be seen".to_owned(),
        ));
    }
    // It is one thing, whose parts are beside each other on a node of their own.
    model.nodes.insert(0, ModelNode::default());
    for (number, node) in model.nodes.iter_mut().enumerate() {
        node.parent = (number > 0).then_some(0);
    }
    let mut notes = looks.notes;
    for (kind, count) in left_out {
        notes.push(format!("{count} of {kind} are left out"));
    }
    Ok(Imported {
        model,
        origin: None,
        credits: Vec::new(),
        notes,
    })
}
