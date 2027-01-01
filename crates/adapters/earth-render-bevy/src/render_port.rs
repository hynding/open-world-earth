//! The rendering port, implemented as a checked command queue.

use crate::apply::build_mesh;
use crate::ledger::{require, require_mask};
use crate::pictures::words;
use crate::shared::{RenderCommand, SharedHandle};
use bevy::mesh::Mesh;
use ow_math::{DVec3, Transform};
use ow_port_render::{
    CameraDesc, CopiedPicture, EnvironmentDesc, InstanceDesc, InstanceHandle, LightDesc,
    LightHandle, MaterialDesc, MaterialHandle, MeshData, MeshHandle, MeshPacker, MeshPacking,
    MeshSender, PictureRequest, ReadyMesh, RenderCapabilities, RenderError, RenderPort,
    RenderStats, SeaDesc, TextureData, TextureHandle, sharpness_of, validate_look,
    LightHandle, MaterialDesc, MaterialHandle, MeshBones, MeshData, MeshHandle, MeshPacker,
    MeshPacking, PictureRequest, ReadyMesh, RenderCapabilities, RenderError, RenderPort,
    RenderStats, SeaDesc, TextureData, TextureHandle, check_bones, sharpness_of, validate_look,
};

/// A mesh as Bevy holds it, made ahead of the frame that adds it.
pub(crate) struct Packed {
    pub(crate) mesh: Box<Mesh>,
    pub(crate) triangles: u64,
}

/// Checks and packs a mesh. An unsound one is left as it is, for the port to say so.
pub(crate) fn packed_ahead(mesh: MeshData, within_m: f32) -> ReadyMesh {
    if mesh.validate().is_err() {
        return ReadyMesh::plain(mesh, within_m);
    }
    let triangles = mesh.triangle_count() as u64;
    let packing = MeshPacking::of(&mesh, within_m);
    let bytes = packing.bytes(mesh.positions.len(), mesh.indices.len());
    let mesh = Box::new(build_mesh(mesh, packing));
    ReadyMesh::own(bytes, Packed { mesh, triangles })
}

/// Makes meshes ready without a renderer, and sends them: for a copy of this program that helps
/// another one.
pub fn meshes_to_send() -> (MeshPacker, MeshSender) {
    (packed_ahead, crate::sending::SENDER)
}

/// The rendering port backed by Bevy.
pub struct BevyRender {
    pub(crate) shared: SharedHandle,
}

impl RenderPort for BevyRender {
    fn capabilities(&self) -> RenderCapabilities {
        self.shared.lock().render_capabilities.clone()
    }

    fn create_mesh(&mut self, mesh: MeshData) -> Result<MeshHandle, RenderError> {
        self.create_rough_mesh(mesh, 0.0)
    }

    fn create_rough_mesh(
        &mut self,
        mesh: MeshData,
        within_m: f32,
    ) -> Result<MeshHandle, RenderError> {
        mesh.validate()?;
        let mut shared = self.shared.lock();
        let handle = shared.ledger.allocate();
        shared
            .ledger
            .meshes
            .insert(handle, mesh.triangle_count() as u64);
        shared
            .commands
            .push(RenderCommand::CreateMesh(handle, mesh, within_m));
        Ok(MeshHandle(handle))
    }

    fn mesh_packer(&self) -> MeshPacker {
        packed_ahead
    }

    fn mesh_sender(&self) -> Option<MeshSender> {
        Some(crate::sending::SENDER)
    }

    fn create_ready_mesh(&mut self, mesh: ReadyMesh) -> Result<MeshHandle, RenderError> {
        let Packed { mesh, triangles } = match mesh.into_own::<Packed>() {
            Ok(packed) => packed,
            Err(other) => {
                let (mesh, within_m) = other.into_plain().map_err(|_| {
                    RenderError::InvalidData(
                        "the mesh was made ready for another renderer".to_owned(),
                    )
                })?;
                return self.create_rough_mesh(mesh, within_m);
            }
        };
        let mut shared = self.shared.lock();
        let handle = shared.ledger.allocate();
        shared.ledger.meshes.insert(handle, triangles);
        shared.commands.push(RenderCommand::AddMesh(handle, mesh));
        Ok(MeshHandle(handle))
    }

    fn create_boned_mesh(
        &mut self,
        mesh: MeshData,
        bones: MeshBones,
    ) -> Result<MeshHandle, RenderError> {
        mesh.validate()?;
        bones.validate(&mesh)?;
        let mut shared = self.shared.lock();
        let handle = shared.ledger.allocate();
        let triangles = mesh.triangle_count() as u64;
        shared.ledger.meshes.insert(handle, triangles);
        shared.ledger.boned.insert(handle, bones.count);
        shared
            .commands
            .push(RenderCommand::CreateBonedMesh(handle, mesh, bones));
        Ok(MeshHandle(handle))
    }

    fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), RenderError> {
        let mut shared = self.shared.lock();
        require(shared.ledger.meshes.remove(&mesh.0).is_some(), mesh.0)?;
        shared.ledger.boned.remove(&mesh.0);
        shared.commands.push(RenderCommand::DestroyMesh(mesh.0));
        Ok(())
    }

    fn create_texture(&mut self, texture: TextureData) -> Result<TextureHandle, RenderError> {
        texture.validate()?;
        let mut shared = self.shared.lock();
        texture.is_taken_by(&shared.render_capabilities)?;
        let handle = shared.ledger.allocate();
        shared
            .ledger
            .textures
            .insert(handle, texture.pixels.len() as u64);
        shared
            .commands
            .push(RenderCommand::CreateTexture(handle, texture));
        Ok(TextureHandle(handle))
    }

    fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), RenderError> {
        let mut shared = self.shared.lock();
        require(
            shared.ledger.textures.remove(&texture.0).is_some(),
            texture.0,
        )?;
        shared
            .commands
            .push(RenderCommand::DestroyTexture(texture.0));
        Ok(())
    }

    fn create_material(&mut self, material: MaterialDesc) -> Result<MaterialHandle, RenderError> {
        material.validate()?;
        let mut shared = self.shared.lock();
        let pictures = [
            material.base_color_texture,
            material.roughness_texture,
            material.emissive_texture,
        ];
        for texture in pictures.into_iter().flatten() {
            require(shared.ledger.textures.contains_key(&texture.0), texture.0)?;
        }
        let handle = shared.ledger.allocate();
        shared.ledger.materials.insert(handle);
        shared
            .commands
            .push(RenderCommand::CreateMaterial(handle, material));
        Ok(MaterialHandle(handle))
    }

    fn set_material_look(
        &mut self,
        material: MaterialHandle,
        base_color: [f32; 4],
        roughness: f32,
    ) -> Result<(), RenderError> {
        validate_look(base_color, roughness)?;
        let mut shared = self.shared.lock();
        require(shared.ledger.materials.contains(&material.0), material.0)?;
        shared.commands.push(RenderCommand::SetMaterialLook(
            material.0, base_color, roughness,
        ));
        Ok(())
    }

    fn destroy_material(&mut self, material: MaterialHandle) -> Result<(), RenderError> {
        let mut shared = self.shared.lock();
        require(shared.ledger.materials.remove(&material.0), material.0)?;
        shared
            .commands
            .push(RenderCommand::DestroyMaterial(material.0));
        Ok(())
    }

    fn spawn_instance(&mut self, instance: InstanceDesc) -> Result<InstanceHandle, RenderError> {
        let mut shared = self.shared.lock();
        require(
            shared.ledger.meshes.contains_key(&instance.mesh.0),
            instance.mesh.0,
        )?;
        require(
            shared.ledger.materials.contains(&instance.material.0),
            instance.material.0,
        )?;
        let handle = shared.ledger.allocate();
        let bones = shared.ledger.boned.get(&instance.mesh.0).copied();
        shared.ledger.instances.insert(handle, bones);
        shared
            .commands
            .push(RenderCommand::SpawnInstance(handle, instance));
        Ok(InstanceHandle(handle))
    }

    fn set_instance_transform(
        &mut self,
        instance: InstanceHandle,
        transform: Transform,
    ) -> Result<(), RenderError> {
        let mut shared = self.shared.lock();
        require(
            shared.ledger.instances.contains_key(&instance.0),
            instance.0,
        )?;
        shared
            .commands
            .push(RenderCommand::SetInstanceTransform(instance.0, transform));
        Ok(())
    }

    fn set_instance_bones(
        &mut self,
        instance: InstanceHandle,
        bones: &[Transform],
    ) -> Result<(), RenderError> {
        let mut shared = self.shared.lock();
        let count = shared.ledger.instances.get(&instance.0).copied();
        check_bones(count.ok_or(RenderError::UnknownHandle(instance.0))?, bones)?;
        shared
            .commands
            .push(RenderCommand::SetInstanceBones(instance.0, bones.to_vec()));
        Ok(())
    }

    fn set_instance_visible(
        &mut self,
        instance: InstanceHandle,
        visible: bool,
    ) -> Result<(), RenderError> {
        let mut shared = self.shared.lock();
        require(
            shared.ledger.instances.contains_key(&instance.0),
            instance.0,
        )?;
        shared
            .commands
            .push(RenderCommand::SetInstanceVisible(instance.0, visible));
        Ok(())
    }

    fn despawn_instance(&mut self, instance: InstanceHandle) -> Result<(), RenderError> {
        let mut shared = self.shared.lock();
        require(
            shared.ledger.instances.remove(&instance.0).is_some(),
            instance.0,
        )?;
        shared
            .commands
            .push(RenderCommand::DespawnInstance(instance.0));
        Ok(())
    }

    fn spawn_light(&mut self, light: LightDesc) -> Result<LightHandle, RenderError> {
        let mut shared = self.shared.lock();
        require_mask(&shared.ledger, &light)?;
        let handle = shared.ledger.allocate();
        shared.ledger.lights.insert(handle);
        shared
            .commands
            .push(RenderCommand::SpawnLight(handle, light));
        Ok(LightHandle(handle))
    }

    fn update_light(&mut self, light: LightHandle, desc: LightDesc) -> Result<(), RenderError> {
        let mut shared = self.shared.lock();
        require(shared.ledger.lights.contains(&light.0), light.0)?;
        require_mask(&shared.ledger, &desc)?;
        shared
            .commands
            .push(RenderCommand::UpdateLight(light.0, desc));
        Ok(())
    }

    fn despawn_light(&mut self, light: LightHandle) -> Result<(), RenderError> {
        let mut shared = self.shared.lock();
        require(shared.ledger.lights.remove(&light.0), light.0)?;
        shared.commands.push(RenderCommand::DespawnLight(light.0));
        Ok(())
    }

    fn set_camera(&mut self, camera: CameraDesc) {
        self.shared
            .lock()
            .commands
            .push(RenderCommand::SetCamera(camera));
    }

    fn set_environment(&mut self, environment: EnvironmentDesc) {
        self.shared
            .lock()
            .commands
            .push(RenderCommand::SetEnvironment(environment));
    }

    fn set_sea(&mut self, sea: SeaDesc) {
        self.shared.lock().commands.push(RenderCommand::SetSea(sea));
    }

    fn set_sharpness(&mut self, share: f32) {
        self.shared
            .lock()
            .commands
            .push(RenderCommand::SetSharpness(sharpness_of(share)));
    }

    fn set_origin(&mut self, origin: DVec3) {
        self.shared
            .lock()
            .commands
            .push(RenderCommand::SetOrigin(origin));
    }

    fn take_picture(&mut self, name: &str) -> Result<String, RenderError> {
        let mut shared = self.shared.lock();
        let file = shared.album.file_for(name)?;
        let words = words(&file);
        shared.commands.push(RenderCommand::TakePicture(file));
        Ok(words)
    }

    fn copy_picture(&mut self, most_px: u32) -> Result<PictureRequest, RenderError> {
        let mut shared = self.shared.lock();
        shared.copies += 1;
        let number = shared.copies;
        shared
            .commands
            .push(RenderCommand::CopyPicture(number, most_px.max(1)));
        Ok(PictureRequest(number))
    }

    fn copied_pictures(&mut self) -> Vec<CopiedPicture> {
        let mut copied = std::mem::take(&mut self.shared.lock().copied);
        copied.sort_by_key(|picture| picture.request);
        copied
    }

    fn stats(&self) -> RenderStats {
        self.shared.lock().ledger.stats()
    }
}
