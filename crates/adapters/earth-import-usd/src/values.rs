//! Values of attributes as plain numbers, whichever of their many types they
//! have.

use openusd::usd::{Attribute, Prim, Stage, TimeCode};
use openusd::vt::Value;

/// The value of an attribute at the beginning of the scene.
fn value(attribute: &Attribute) -> Option<Value> {
    let start = TimeCode::new(attribute.stage().start_time_code());
    let at_start = attribute.get_at::<Value>(start).ok().flatten();
    at_start.or_else(|| attribute.get::<Value>().ok().flatten())
}

/// The value of an attribute of a thing, by its name.
pub(crate) fn of(prim: &Prim, name: &str) -> Option<Value> {
    value(&prim.attribute(name))
}

/// A number about the whole scene.
pub(crate) fn about(stage: &Stage, name: &str) -> Option<Value> {
    stage.stage_metadata(name).ok().flatten()
}

pub(crate) fn number(value: &Value) -> Option<f64> {
    Some(match value {
        Value::Double(it) => *it,
        Value::Float(it) => f64::from(*it),
        Value::Half(it) => f64::from(*it),
        Value::Int(it) => f64::from(*it),
        Value::Int64(it) => *it as f64,
        _ => return None,
    })
    .filter(|it| it.is_finite())
}

pub(crate) fn word(value: &Value) -> Option<String> {
    match value {
        Value::Token(it) => Some(it.to_string()),
        Value::String(it) => Some(it.clone()),
        _ => None,
    }
}

pub(crate) fn words(value: &Value) -> Vec<String> {
    match value {
        Value::TokenVec(all) => all.iter().map(ToString::to_string).collect(),
        Value::StringVec(all) => all.clone(),
        _ => Vec::new(),
    }
}

pub(crate) fn wholes(value: &Value) -> Vec<i64> {
    match value {
        Value::IntVec(all) => all.iter().map(|it| i64::from(*it)).collect(),
        Value::Int64Vec(all) => all.clone(),
        Value::UintVec(all) => all.iter().map(|it| i64::from(*it)).collect(),
        _ => Vec::new(),
    }
}

/// Three numbers.
pub(crate) fn three(value: &Value) -> Option<[f64; 3]> {
    Some(match value {
        Value::Vec3f(it) => [it.x, it.y, it.z].map(f64::from),
        Value::Vec3d(it) => [it.x, it.y, it.z],
        Value::Vec3h(it) => [it.x, it.y, it.z].map(f64::from),
        _ => return None,
    })
    .filter(|it| it.iter().all(|it| it.is_finite()))
}

/// Many times three numbers. What is no number is 0.
pub(crate) fn threes(value: &Value) -> Vec<[f64; 3]> {
    let all: Vec<[f64; 3]> = match value {
        Value::Vec3fVec(all) => (all.iter())
            .map(|it| [it.x, it.y, it.z].map(f64::from))
            .collect(),
        Value::Vec3dVec(all) => all.iter().map(|it| [it.x, it.y, it.z]).collect(),
        Value::Vec3hVec(all) => (all.iter())
            .map(|it| [it.x, it.y, it.z].map(f64::from))
            .collect(),
        _ => Vec::new(),
    };
    let plain = |it: f64| if it.is_finite() { it } else { 0.0 };
    all.into_iter().map(|it| it.map(plain)).collect()
}

/// Many times two numbers. What is no number is 0.
pub(crate) fn twos(value: &Value) -> Vec<[f32; 2]> {
    let all: Vec<[f32; 2]> = match value {
        Value::Vec2fVec(all) => all.iter().map(|it| [it.x, it.y]).collect(),
        Value::Vec2dVec(all) => (all.iter()).map(|it| [it.x as f32, it.y as f32]).collect(),
        Value::Vec2hVec(all) => (all.iter()).map(|it| [it.x, it.y].map(f32::from)).collect(),
        _ => Vec::new(),
    };
    let plain = |it: f32| if it.is_finite() { it } else { 0.0 };
    all.into_iter().map(|it| it.map(plain)).collect()
}

/// The sixteen numbers of a matrix, row by row.
pub(crate) fn sixteen(value: &Value) -> Option<[f64; 16]> {
    match value {
        Value::Matrix4d(it) => Some(it.0).filter(|it| it.iter().all(|it| it.is_finite())),
        _ => None,
    }
}

/// A turn, as x, y, z and w.
pub(crate) fn turn(value: &Value) -> Option<[f64; 4]> {
    Some(match value {
        Value::Quatf(it) => [it.x, it.y, it.z, it.w].map(f64::from),
        Value::Quatd(it) => [it.x, it.y, it.z, it.w],
        Value::Quath(it) => [it.x, it.y, it.z, it.w].map(f64::from),
        _ => return None,
    })
    .filter(|it| it.iter().all(|it| it.is_finite()))
}
