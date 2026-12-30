//! The scene as plain data, and the rendering port over it.

use ow_math::{DVec3, Transform};
use ow_port_render::{
    CameraDesc, CopiedPicture, EnvironmentDesc, InstanceDesc, InstanceHandle, LightDesc,
    LightHandle, MaterialDesc, MaterialHandle, MeshData, MeshHandle, PictureRequest,
    RenderCapabilities, RenderError, RenderPort, RenderStats, SeaDesc, TextureData, TextureHandle,
    validate_look,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Everything the port has been told, and what the graphics device has
/// not yet been given.
pub(crate) struct Scene {
    /// The last handle given out.
    next_handle: u64,
    /// Live meshes and their triangle counts.
    pub(crate) meshes: BTreeMap<u64, u64>,
    /// Live textures and their sizes in bytes.
    pub(crate) textures: BTreeMap<u64, u64>,
    /// Live materials.
    pub(crate) materials: BTreeMap<u64, MaterialDesc>,
    /// Live instances.
    pub(crate) instances: BTreeMap<u64, InstanceDesc>,
    /// Live lights.
    pub(crate) lights: BTreeMap<u64, LightDesc>,
    /// Meshes the device has not been given yet.
    pub(crate) new_meshes: Vec<(u64, MeshData)>,
    /// Textures the device has not been given yet.
    pub(crate) new_textures: Vec<(u64, TextureData)>,
    /// Meshes the device may let go of.
    pub(crate) dead_meshes: Vec<u64>,
    /// Textures the device may let go of.
    pub(crate) dead_textures: Vec<u64>,
    /// Where the scene is seen from, once it has been said.
    pub(crate) camera: Option<CameraDesc>,
    /// The sky, the ambient light and the fog.
    pub(crate) environment: EnvironmentDesc,
    /// What the device can do, known once the host has started.
    pub(crate) capabilities: RenderCapabilities,
}

impl Scene {
    fn allocate(&mut self) -> u64 {
        self.next_handle += 1;
        self.next_handle
    }
}

/// The scene, shared by the port and the host.
#[derive(Clone)]
pub(crate) struct SceneHandle(Arc<Mutex<Scene>>);

impl SceneHandle {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(Scene {
            next_handle: 0,
            meshes: BTreeMap::new(),
            textures: BTreeMap::new(),
            materials: BTreeMap::new(),
            instances: BTreeMap::new(),
            lights: BTreeMap::new(),
            new_meshes: Vec::new(),
            new_textures: Vec::new(),
            dead_meshes: Vec::new(),
            dead_textures: Vec::new(),
            camera: None,
            environment: EnvironmentDesc::default(),
            capabilities: RenderCapabilities::headless("wgpu (not started)"),
        })))
    }

    /// Locks the scene. A poisoned lock only means another thread
    /// panicked while holding it; the maps inside are still well formed.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Scene> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Fails unless the picture a light shines through, if any, is one that is held.
fn require_mask(scene: &Scene, light: &LightDesc) -> Result<(), RenderError> {
    let Some(mask) = light.mask else {
        return Ok(());
    };
    mask.validate()?;
    require(scene.textures.contains_key(&mask.picture.0), mask.picture.0)
}

/// Fails with [`RenderError::UnknownHandle`] unless `known` is true.
fn require(known: bool, handle: u64) -> Result<(), RenderError> {
    if known {
        Ok(())
    } else {
        Err(RenderError::UnknownHandle(handle))
    }
}

/// The rendering port backed by the thin wgpu renderer.
pub struct WgpuRender {
    pub(crate) scene: SceneHandle,
}

impl RenderPort for WgpuRender {
    fn capabilities(&self) -> RenderCapabilities {
        self.scene.lock().capabilities.clone()
    }

    fn create_mesh(&mut self, mesh: MeshData) -> Result<MeshHandle, RenderError> {
        mesh.validate()?;
        let mut scene = self.scene.lock();
        let handle = scene.allocate();
        scene.meshes.insert(handle, mesh.triangle_count() as u64);
        scene.new_meshes.push((handle, mesh));
        Ok(MeshHandle(handle))
    }

    fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), RenderError> {
        let mut scene = self.scene.lock();
        require(scene.meshes.remove(&mesh.0).is_some(), mesh.0)?;
        scene.new_meshes.retain(|(handle, _)| *handle != mesh.0);
        scene.dead_meshes.push(mesh.0);
        Ok(())
    }

    fn create_texture(&mut self, texture: TextureData) -> Result<TextureHandle, RenderError> {
        texture.validate()?;
        texture.is_taken_by(&self.capabilities())?;
        let mut scene = self.scene.lock();
        let handle = scene.allocate();
        scene.textures.insert(handle, texture.pixels.len() as u64);
        scene.new_textures.push((handle, texture));
        Ok(TextureHandle(handle))
    }

    fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), RenderError> {
        let mut scene = self.scene.lock();
        require(scene.textures.remove(&texture.0).is_some(), texture.0)?;
        scene
            .new_textures
            .retain(|(handle, _)| *handle != texture.0);
        scene.dead_textures.push(texture.0);
        Ok(())
    }

    fn create_material(&mut self, material: MaterialDesc) -> Result<MaterialHandle, RenderError> {
        // Neither ripples nor swell are drawn: this renderer has no
        // mirror-like shine for them to catch.
        material.validate()?;
        let mut scene = self.scene.lock();
        let pictures = [
            material.base_color_texture,
            material.roughness_texture,
            material.emissive_texture,
        ];
        for texture in pictures.into_iter().flatten() {
            require(scene.textures.contains_key(&texture.0), texture.0)?;
        }
        let handle = scene.allocate();
        scene.materials.insert(handle, material);
        Ok(MaterialHandle(handle))
    }

    fn set_material_look(
        &mut self,
        material: MaterialHandle,
        base_color: [f32; 4],
        roughness: f32,
    ) -> Result<(), RenderError> {
        validate_look(base_color, roughness)?;
        let mut scene = self.scene.lock();
        let desc = scene
            .materials
            .get_mut(&material.0)
            .ok_or(RenderError::UnknownHandle(material.0))?;
        (desc.base_color, desc.roughness) = (base_color, roughness);
        Ok(())
    }

    fn destroy_material(&mut self, material: MaterialHandle) -> Result<(), RenderError> {
        let mut scene = self.scene.lock();
        require(scene.materials.remove(&material.0).is_some(), material.0)
    }

    fn spawn_instance(&mut self, instance: InstanceDesc) -> Result<InstanceHandle, RenderError> {
        let mut scene = self.scene.lock();
        require(scene.meshes.contains_key(&instance.mesh.0), instance.mesh.0)?;
        require(
            scene.materials.contains_key(&instance.material.0),
            instance.material.0,
        )?;
        let handle = scene.allocate();
        scene.instances.insert(handle, instance);
        Ok(InstanceHandle(handle))
    }

    fn set_instance_transform(
        &mut self,
        instance: InstanceHandle,
        transform: Transform,
    ) -> Result<(), RenderError> {
        let mut scene = self.scene.lock();
        match scene.instances.get_mut(&instance.0) {
            Some(stored) => {
                stored.transform = transform;
                Ok(())
            }
            None => Err(RenderError::UnknownHandle(instance.0)),
        }
    }

    fn set_instance_visible(
        &mut self,
        instance: InstanceHandle,
        visible: bool,
    ) -> Result<(), RenderError> {
        let mut scene = self.scene.lock();
        match scene.instances.get_mut(&instance.0) {
            Some(stored) => {
                stored.visible = visible;
                Ok(())
            }
            None => Err(RenderError::UnknownHandle(instance.0)),
        }
    }

    fn despawn_instance(&mut self, instance: InstanceHandle) -> Result<(), RenderError> {
        let mut scene = self.scene.lock();
        require(scene.instances.remove(&instance.0).is_some(), instance.0)
    }

    fn spawn_light(&mut self, light: LightDesc) -> Result<LightHandle, RenderError> {
        let mut scene = self.scene.lock();
        require_mask(&scene, &light)?;
        let handle = scene.allocate();
        scene.lights.insert(handle, light);
        Ok(LightHandle(handle))
    }

    fn update_light(&mut self, light: LightHandle, desc: LightDesc) -> Result<(), RenderError> {
        let mut scene = self.scene.lock();
        require_mask(&scene, &desc)?;
        match scene.lights.get_mut(&light.0) {
            Some(stored) => {
                *stored = desc;
                Ok(())
            }
            None => Err(RenderError::UnknownHandle(light.0)),
        }
    }

    fn despawn_light(&mut self, light: LightHandle) -> Result<(), RenderError> {
        let mut scene = self.scene.lock();
        require(scene.lights.remove(&light.0).is_some(), light.0)
    }

    fn set_camera(&mut self, camera: CameraDesc) {
        self.scene.lock().camera = Some(camera);
    }

    fn set_environment(&mut self, environment: EnvironmentDesc) {
        self.scene.lock().environment = environment;
    }

    fn set_sea(&mut self, _sea: SeaDesc) {
        // Water is drawn flat and still.
    }

    fn set_sharpness(&mut self, _share: f32) {
        // One picture is drawn at the end, and all of it.
    }

    fn set_origin(&mut self, _origin: DVec3) {
        // Every position is measured from the camera in 64 bits before it
        // is narrowed, so this renderer needs no origin of its own.
    }

    fn copy_picture(&mut self, _most_px: u32) -> Result<PictureRequest, RenderError> {
        Err(RenderError::Unsupported("giving frames back".to_owned()))
    }

    fn copied_pictures(&mut self) -> Vec<CopiedPicture> {
        Vec::new()
    }

    fn take_picture(&mut self, _name: &str) -> Result<String, RenderError> {
        // It ends in one picture, which its host asks for.
        Err(RenderError::Unsupported(
            "pictures along the way".to_owned(),
        ))
    }

    fn stats(&self) -> RenderStats {
        let scene = self.scene.lock();
        RenderStats {
            meshes: scene.meshes.len(),
            textures: scene.textures.len(),
            materials: scene.materials.len(),
            instances: scene.instances.len(),
            lights: scene.lights.len(),
            mesh_triangles: scene.meshes.values().sum(),
            texture_bytes: scene.textures.values().sum(),
        }
    }
}
