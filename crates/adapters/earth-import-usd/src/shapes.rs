//! The faces of meshes and of the simple solids a scene may be made of.

use crate::values;
use openusd::usd::Prim;
use ow_math::DVec3;
use std::f64::consts::TAU;

/// The most corners of faces that one mesh may have.
const MOST_CORNERS: usize = 20_000_000;
/// How many sides a round solid has, and how many rows a ball.
const SIDES: usize = 24;
const ROWS: usize = 12;

/// What is known of each corner of each face: a number that says which values
/// are its own, and the values.
#[derive(Debug, Clone, Default)]
pub(crate) struct Known<T> {
    pub(crate) values: Vec<T>,
    /// Which of them each corner has.
    pub(crate) of: Vec<usize>,
}

impl<T: Copy> Known<T> {
    pub(crate) fn at(&self, corner: usize) -> Option<T> {
        self.values.get(*self.of.get(corner)?).copied()
    }
}

/// Flat faces with any number of corners.
#[derive(Debug, Clone, Default)]
pub(crate) struct Shape {
    pub(crate) points: Vec<DVec3>,
    /// How many corners each face has, and the point at each.
    pub(crate) counts: Vec<usize>,
    pub(crate) corners: Vec<usize>,
    pub(crate) normals: Known<DVec3>,
    pub(crate) uvs: Known<[f32; 2]>,
    pub(crate) colors: Known<[f32; 3]>,
    /// Whether its corners are round and not sharp where it has no normals.
    pub(crate) is_smooth: bool,
    pub(crate) is_double_sided: bool,
    /// Whether its faces run the other way round.
    pub(crate) is_left_handed: bool,
}

/// Which value of a list each corner has, by how the list says it is spread.
fn spread(
    how: &str,
    long: usize,
    order: Option<&[i64]>,
    counts: &[usize],
    corners: &[usize],
) -> Vec<usize> {
    let each: Vec<usize> = match how {
        "faceVarying" => (0..corners.len()).collect(),
        "vertex" | "varying" => corners.to_vec(),
        "uniform" => (counts.iter().enumerate())
            .flat_map(|(face, count)| std::iter::repeat_n(face, *count))
            .collect(),
        "constant" => vec![0; corners.len()],
        // A list that does not say is taken by its length.
        _ if long == corners.len() && order.is_none() => (0..corners.len()).collect(),
        _ if long == 1 => vec![0; corners.len()],
        _ => corners.to_vec(),
    };
    match order {
        Some(order) => (each.into_iter())
            .map(|it| order.get(it).and_then(|it| usize::try_from(*it).ok()))
            .map(|it| it.unwrap_or(usize::MAX))
            .collect(),
        None => each,
    }
}

/// How the values of an attribute are spread over a mesh, if it says so.
fn spreads(prim: &Prim, name: &str) -> String {
    let how = prim
        .attribute(name)
        .metadata::<openusd::vt::Value>("interpolation");
    let how = how.ok().flatten();
    how.as_ref().and_then(values::word).unwrap_or_default()
}

fn order_of(prim: &Prim, name: &str) -> Option<Vec<i64>> {
    values::of(prim, &format!("{name}:indices")).map(|it| values::wholes(&it))
}

/// The faces of a mesh. Nothing of one that has none, or whose numbers do not
/// fit each other.
pub(crate) fn mesh(prim: &Prim) -> Option<Shape> {
    let points = values::threes(&values::of(prim, "points")?);
    let counts = values::wholes(&values::of(prim, "faceVertexCounts")?);
    let corners = values::wholes(&values::of(prim, "faceVertexIndices")?);
    let whole = |all: Vec<i64>| -> Option<Vec<usize>> {
        all.into_iter().map(|it| usize::try_from(it).ok()).collect()
    };
    let (counts, corners) = (whole(counts)?, whole(corners)?);
    let all = counts
        .iter()
        .try_fold(0_usize, |sum, it| sum.checked_add(*it))?;
    if all != corners.len() || all > MOST_CORNERS || corners.iter().any(|it| *it >= points.len()) {
        return None;
    }
    let mut shape = Shape {
        points: points.into_iter().map(DVec3::from_array).collect(),
        ..Shape::default()
    };
    // The same may be under two names, of which the longer one wins.
    for name in ["primvars:normals", "normals"] {
        let Some(normals) = values::of(prim, name) else {
            continue;
        };
        let normals = values::threes(&normals);
        let order = order_of(prim, name);
        let how = spreads(prim, name);
        shape.normals = Known {
            of: spread(&how, normals.len(), order.as_deref(), &counts, &corners),
            values: normals.into_iter().map(DVec3::from_array).collect(),
        };
        break;
    }
    for name in [
        "primvars:st",
        "primvars:UVMap",
        "primvars:st0",
        "primvars:map1",
        "primvars:uv",
    ] {
        let Some(uvs) = values::of(prim, name) else {
            continue;
        };
        let uvs = values::twos(&uvs);
        let order = order_of(prim, name);
        let how = spreads(prim, name);
        shape.uvs = Known {
            of: spread(&how, uvs.len(), order.as_deref(), &counts, &corners),
            // Pictures have their first row at the top here, and there below.
            values: uvs.into_iter().map(|[u, v]| [u, 1.0 - v]).collect(),
        };
        break;
    }
    let name = "primvars:displayColor";
    if let Some(colors) = values::of(prim, name) {
        let colors = values::threes(&colors);
        let order = order_of(prim, name);
        let how = spreads(prim, name);
        shape.colors = Known {
            of: spread(&how, colors.len(), order.as_deref(), &counts, &corners),
            values: (colors.into_iter())
                .map(|it| it.map(|it| it.clamp(0.0, 1.0) as f32))
                .collect(),
        };
    }
    let word = |name: &str| values::of(prim, name).and_then(|it| values::word(&it));
    shape.is_smooth = word("subdivisionScheme").is_none_or(|it| it != "none");
    shape.is_left_handed = word("orientation").is_some_and(|it| it == "leftHanded");
    shape.is_double_sided = matches!(
        values::of(prim, "doubleSided"),
        Some(openusd::vt::Value::Bool(true))
    );
    shape.counts = counts;
    shape.corners = corners;
    Some(shape)
}

/// A solid of rings of corners round an axis, each `(how far out, how high)`.
/// The ends are closed where they are not points.
fn turned(rings: &[(f64, f64)], is_smooth: bool) -> Shape {
    let mut shape = Shape {
        is_smooth,
        ..Shape::default()
    };
    for (out, high) in rings {
        for side in 0..SIDES {
            let (sin, cos) = (side as f64 / SIDES as f64 * TAU).sin_cos();
            shape.points.push(DVec3::new(cos * out, sin * out, *high));
        }
    }
    let at = |ring: usize, side: usize| ring * SIDES + side % SIDES;
    for ring in 1..rings.len() {
        for side in 0..SIDES {
            shape.counts.push(4);
            shape.corners.extend([
                at(ring - 1, side),
                at(ring - 1, side + 1),
                at(ring, side + 1),
                at(ring, side),
            ]);
        }
    }
    if let (Some((first, _)), Some((last, _))) = (rings.first(), rings.last()) {
        if *first > 0.0 {
            shape.counts.push(SIDES);
            shape.corners.extend((0..SIDES).rev());
        }
        if *last > 0.0 {
            shape.counts.push(SIDES);
            shape
                .corners
                .extend((0..SIDES).map(|side| at(rings.len() - 1, side)));
        }
    }
    shape
}

/// The faces of a solid that is no mesh, if it is one that is known here.
pub(crate) fn solid(prim: &Prim, kind: &str) -> Option<Shape> {
    let number = |name: &str, usual: f64| {
        let value = values::of(prim, name).and_then(|it| values::number(&it));
        value.unwrap_or(usual)
    };
    let mut shape = match kind {
        "Cube" => {
            let half = number("size", 2.0) * 0.5;
            let corner = |it: usize| {
                let side = |bit: usize| if it & bit == 0 { -half } else { half };
                DVec3::new(side(1), side(2), side(4))
            };
            Shape {
                points: (0..8).map(corner).collect(),
                counts: vec![4; 6],
                corners: vec![
                    0, 2, 3, 1, 4, 5, 7, 6, 0, 1, 5, 4, 2, 6, 7, 3, 0, 4, 6, 2, 1, 3, 7, 5,
                ],
                ..Shape::default()
            }
        }
        "Sphere" => {
            let radius = number("radius", 1.0);
            let ring = |row: usize| {
                let (sin, cos) = (row as f64 / ROWS as f64 * TAU * 0.5).sin_cos();
                (sin * radius, -cos * radius)
            };
            let mut rings: Vec<(f64, f64)> = (0..=ROWS).map(ring).collect();
            // Its ends are points.
            if let [(first, _), .., (last, _)] = rings.as_mut_slice() {
                (*first, *last) = (0.0, 0.0);
            }
            turned(&rings, true)
        }
        "Cylinder" => {
            let (radius, half) = (number("radius", 1.0), number("height", 2.0) * 0.5);
            turned(&[(radius, -half), (radius, half)], false)
        }
        "Cone" => {
            let (radius, half) = (number("radius", 1.0), number("height", 2.0) * 0.5);
            turned(&[(radius, -half), (0.0, half)], false)
        }
        _ => return None,
    };
    // Round ones stand along Z unless they say otherwise.
    let axis = values::of(prim, "axis").and_then(|it| values::word(&it));
    if matches!(kind, "Cylinder" | "Cone") {
        for point in &mut shape.points {
            *point = match axis.as_deref() {
                Some("X") => DVec3::new(point.z, point.x, point.y),
                Some("Y") => DVec3::new(point.y, point.z, point.x),
                _ => *point,
            };
        }
    }
    if let Some(color) = values::of(prim, "primvars:displayColor") {
        let color = values::threes(&color).first().copied();
        if let Some(color) = color {
            shape.colors = Known {
                values: vec![color.map(|it| it.clamp(0.0, 1.0) as f32)],
                of: vec![0; shape.corners.len()],
            };
        }
    }
    shape
        .points
        .iter()
        .all(|it| it.is_finite())
        .then_some(shape)
}
