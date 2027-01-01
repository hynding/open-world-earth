//! Bones that point at another one, which VRM files have for sleeves and for
//! what is round a shoulder. They hang on the body beside an arm and not on it,
//! so an arm that goes down would leave its sleeve behind.
//!
//! What such a bone does is to turn as the limb does that leads to its target.
//! It is hung on that limb instead, once, when the file is read, and whoever
//! bends the model then needs to know nothing of it.

use ow_math::{Transform, Vec3};
use ow_port_models::{ModelData, ModelNode};
use std::collections::BTreeMap;

/// How far the size of a limb may be from 1 for something to be hung on it.
const SAME_SIZE: f32 = 1e-3;
const EXTENSION: &str = "VRMC_node_constraint";

/// The node that a node points at, as the file numbers them.
fn target(node: &gltf::Node<'_>) -> Option<usize> {
    let about = node.extension_value(EXTENSION)?;
    let source = about.get("constraint")?.get("aim")?.get("source")?;
    usize::try_from(source.as_u64()?).ok()
}

/// Where each node is in the model, where none on the way there is larger or
/// smaller than it was made.
fn stand(nodes: &[ModelNode]) -> Vec<Option<Transform>> {
    let mut stand: Vec<Option<Transform>> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let own = node.local_transform;
        let is_same = (own.scale - Vec3::ONE).length() < SAME_SIZE;
        let on = match node.parent {
            Some(parent) => stand.get(parent).copied().flatten(),
            None => Some(Transform::IDENTITY),
        };
        stand.push(on.filter(|_| is_same).map(|on| Transform {
            translation: on.transform_point(Vec3::ZERO)
                + (on.rotation.as_dquat()).rotate(own.translation),
            rotation: (on.rotation * own.rotation).normalize(),
            scale: Vec3::ONE,
        }));
    }
    stand
}

/// Hangs each node that points at another on what that one is on. `places` says
/// where the nodes of the file are in the model, and is kept right, for the
/// nodes are put in another order: each after the one it is on.
pub(crate) fn hang_on_limbs(
    document: &gltf::Document,
    model: &mut ModelData,
    places: &mut BTreeMap<usize, usize>,
) {
    let stand = stand(&model.nodes);
    let mut is_any = false;
    for node in document.nodes() {
        let Some(target) = target(&node) else {
            continue;
        };
        let (Some(here), Some(target)) = (places.get(&node.index()), places.get(&target)) else {
            continue;
        };
        let limb = model.nodes.get(*target).and_then(|it| it.parent);
        let Some(limb) = limb.filter(|limb| limb != here) else {
            continue;
        };
        // Nothing hangs on what hangs on it.
        let mut on = Some(limb);
        while let Some(at) = on.filter(|at| at != here) {
            on = model.nodes.get(at).and_then(|it| it.parent);
        }
        let (from, to) = (
            stand.get(limb).copied().flatten(),
            stand.get(*here).copied().flatten(),
        );
        if let (None, Some(from), Some(to)) = (on, from, to)
            && let Some(node) = model.nodes.get_mut(*here)
        {
            let back = from.rotation.inverse();
            node.parent = Some(limb);
            node.local_transform = Transform {
                translation: back.as_dquat().rotate(to.translation - from.translation),
                rotation: (back * to.rotation).normalize(),
                scale: node.local_transform.scale,
            };
            is_any = true;
        }
    }
    if is_any {
        put_in_order(model, places);
    }
}

/// Puts each node after the one it is on.
fn put_in_order(model: &mut ModelData, places: &mut BTreeMap<usize, usize>) {
    let count = model.nodes.len();
    let mut on_it: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut waiting = Vec::new();
    for (number, node) in model.nodes.iter().enumerate().rev() {
        match node.parent.and_then(|parent| on_it.get_mut(parent)) {
            Some(list) => list.push(number),
            None => waiting.push(number),
        }
    }
    let mut moved = vec![0; count];
    let mut nodes = Vec::with_capacity(count);
    while let Some(number) = waiting.pop() {
        if let (Some(slot), Some(node)) = (moved.get_mut(number), model.nodes.get_mut(number)) {
            *slot = nodes.len();
            nodes.push(std::mem::take(node));
        }
        waiting.extend(on_it.get(number).into_iter().flatten());
    }
    let now = |number: usize| moved.get(number).copied().unwrap_or(0);
    for node in &mut nodes {
        node.parent = node.parent.map(now);
    }
    model.nodes = nodes;
    for place in places.values_mut() {
        *place = now(*place);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GltfModels;
    use ow_math::{DVec3, Quat};
    use ow_null::NullCodec;
    use ow_port_models::{ModelLimits, ModelPort};
    use std::sync::Arc;

    fn decode(text: &str) -> ModelData {
        let port = GltfModels::new(Arc::new(NullCodec));
        let file = crate::glb::join(text, &[]).unwrap();
        port.decode(&file, ModelLimits::default()).unwrap()
    }

    #[test]
    fn a_sleeve_hangs_on_the_arm_that_it_points_along() {
        let aims = |source: usize| {
            format!(
                "\"extensions\":{{\"VRMC_node_constraint\":{{\"specVersion\":\"1.0\",\
                 \"constraint\":{{\"aim\":{{\"source\":{source},\"aimAxis\":\"PositiveX\"}}}}}}}}"
            )
        };
        let file = |source: usize, size: f32| {
            format!(
                "{{\"asset\":{{\"version\":\"2.0\"}},\"extensionsUsed\":[\"VRMC_node_constraint\"],\
                 \"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\"nodes\":[\
                 {{\"name\":\"chest\",\"translation\":[0,1.3,0],\"scale\":[{size},1,1],\
                 \"children\":[1,3]}},\
                 {{\"name\":\"sleeve\",\"translation\":[0.1,0,0],\
                 \"rotation\":[0,0,0.6,0.8],\"children\":[2],{}}},\
                 {{\"name\":\"cuff\",\"translation\":[0.2,0,0]}},\
                 {{\"name\":\"arm\",\"translation\":[0.1,0.05,0],\"rotation\":[0,1,0,0],\
                 \"children\":[4]}},\
                 {{\"name\":\"elbow\",\"translation\":[0.25,0,0]}}]}}",
                aims(source)
            )
        };
        let parent = |model: &ModelData, name: &str| {
            let node = model.nodes.iter().find(|it| it.name == name).unwrap();
            node.parent.map(|it| model.nodes[it].name.clone())
        };
        let model = decode(&file(4, 1.0));
        assert_eq!(parent(&model, "sleeve").as_deref(), Some("arm"));
        assert_eq!(parent(&model, "cuff").as_deref(), Some("sleeve"));
        for (number, node) in model.nodes.iter().enumerate() {
            assert!(node.parent.is_none_or(|parent| parent < number));
        }
        // Until something moves, it is where it was.
        let stand = stand(&model.nodes);
        let sleeve = model.nodes.iter().position(|it| it.name == "sleeve");
        let sleeve = stand[sleeve.unwrap()].unwrap();
        let was = DVec3::new(0.1, 1.3, 0.0);
        assert!((sleeve.translation - was).length() < 1e-6, "{sleeve:?}");
        let turn = Quat::from_xyzw(0.0, 0.0, 0.6, 0.8);
        assert!(sleeve.rotation.dot(turn).abs() > 0.999_99);

        // Nothing hangs on itself, on what is on it, or on what is stretched.
        for (source, size) in [(1, 1.0), (2, 1.0), (0, 1.0), (99, 1.0), (4, 2.0)] {
            let model = decode(&file(source, size));
            assert_eq!(
                parent(&model, "sleeve").as_deref(),
                Some("chest"),
                "{source}"
            );
        }
    }
}
