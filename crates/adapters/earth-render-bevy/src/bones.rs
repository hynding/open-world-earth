//! Meshes that bend. Bevy bends one with entities that stand where its bones
//! are; here they stand on the instance, so that it can be moved as a whole.

use crate::apply::place;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::VertexAttributeValues;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use ow_math::DVec3;
use ow_port_render::MeshBones;
use std::collections::HashMap;

/// What the meshes and the instances that bend have beside what all have.
#[derive(Default)]
pub(crate) struct Joints {
    /// How many bones a mesh has.
    pub(crate) meshes: HashMap<u64, usize>,
    /// The entities that stand for the bones of an instance.
    pub(crate) instances: HashMap<u64, Vec<Entity>>,
    /// For each number of bones, what says that they are where the mesh was
    /// made: the core has worked that into where they are.
    at_rest: HashMap<usize, Handle<SkinnedMeshInverseBindposes>>,
}

impl Joints {
    /// Gives an instance its bones, as they are at rest.
    pub(crate) fn spawn(
        &mut self,
        commands: &mut Commands,
        poses: &mut Assets<SkinnedMeshInverseBindposes>,
        handle: u64,
        instance: Entity,
        count: usize,
    ) {
        let at_rest = self.at_rest.entry(count).or_insert_with(|| {
            poses.add(SkinnedMeshInverseBindposes::from(vec![
                Mat4::IDENTITY;
                count
            ]))
        });
        let joints: Vec<Entity> = (0..count)
            .map(|_| {
                commands
                    .spawn((Transform::IDENTITY, ChildOf(instance)))
                    .id()
            })
            .collect();
        commands.entity(instance).insert((
            SkinnedMesh {
                inverse_bindposes: at_rest.clone(),
                joints: joints.clone(),
            },
            // The box of the mesh is the one at rest, and an arm may leave it.
            NoFrustumCulling,
        ));
        self.instances.insert(handle, joints);
    }

    /// Puts the bones of an instance where they now are.
    pub(crate) fn bend(&self, commands: &mut Commands, handle: u64, bones: &[ow_math::Transform]) {
        let joints = self.instances.get(&handle).into_iter().flatten();
        for (joint, bone) in joints.zip(bones) {
            commands.entity(*joint).insert(place(bone, DVec3::ZERO));
        }
    }
}

/// Ties the vertices of a mesh to its bones.
pub(crate) fn tie(mesh: Mesh, bones: MeshBones) -> Mesh {
    let wide = |these: [u8; 4]| these.map(u16::from);
    mesh.with_inserted_attribute(
        Mesh::ATTRIBUTE_JOINT_INDEX,
        VertexAttributeValues::Uint16x4(bones.bones.into_iter().map(wide).collect()),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, bones.shares)
}
