//! The state shared between the ports and the Bevy systems.

use crate::ledger::Ledger;
use crate::pictures::Album;
use bevy::mesh::Mesh;
use ow_math::{DVec3, Transform};
use ow_port_platform::{InputEvent, PlatformCapabilities, Rumble, Viewport};
use ow_port_render::{
    CameraDesc, CopiedPicture, EnvironmentDesc, InstanceDesc, LightDesc, MaterialDesc, MeshBones,
    MeshData, RenderCapabilities, SeaDesc, TextureData,
};
use ow_port_ui::{UiEvent, UiFrame};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// One render call, waiting to be applied to Bevy at the end of the frame.
pub(crate) enum RenderCommand {
    /// How far each vertex may be moved, in metres, comes last.
    CreateMesh(u64, MeshData, f32),
    /// One that was made ready ahead of time.
    AddMesh(u64, Box<Mesh>),
    /// One that bends.
    CreateBonedMesh(u64, MeshData, MeshBones),
    DestroyMesh(u64),
    CreateTexture(u64, TextureData),
    DestroyTexture(u64),
    CreateMaterial(u64, MaterialDesc),
    /// Another base colour and another roughness.
    SetMaterialLook(u64, [f32; 4], f32),
    DestroyMaterial(u64),
    SpawnInstance(u64, InstanceDesc),
    SetInstanceTransform(u64, Transform),
    SetInstanceBones(u64, Vec<Transform>),
    SetInstanceVisible(u64, bool),
    DespawnInstance(u64),
    SpawnLight(u64, LightDesc),
    UpdateLight(u64, LightDesc),
    DespawnLight(u64),
    SetCamera(CameraDesc),
    SetEnvironment(EnvironmentDesc),
    SetSea(SeaDesc),
    /// The share of the window's dots along each side that the scene is drawn with.
    SetSharpness(f32),
    SetOrigin(DVec3),
    TakePicture(PathBuf),
    /// The number of the request, and the most pixels along the longer side.
    CopyPicture(u64, u32),
}

/// Everything the ports and the Bevy systems both touch.
pub(crate) struct Shared {
    pub(crate) ledger: Ledger,
    pub(crate) commands: Vec<RenderCommand>,
    pub(crate) render_capabilities: RenderCapabilities,
    pub(crate) platform_capabilities: PlatformCapabilities,
    pub(crate) input: Vec<InputEvent>,
    pub(crate) viewport: Viewport,
    pub(crate) pointer_capture: Option<bool>,
    /// The rumbles the gamepads have not been sent yet.
    pub(crate) rumbles: Vec<Rumble>,
    pub(crate) exit_requested: bool,
    /// Where the player's pictures go.
    pub(crate) album: Album,
    /// The number the last frame asked for by the core has.
    pub(crate) copies: u64,
    /// The frames the core has not collected yet.
    pub(crate) copied: Vec<CopiedPicture>,
    /// The interface to draw, when it has changed since it was last drawn.
    pub(crate) ui_frame: Option<UiFrame>,
    /// What the player did to the interface since the core last asked.
    pub(crate) ui_events: Vec<UiEvent>,
}

/// A handle to the shared state that can be cloned into each port and into
/// Bevy as a resource.
#[derive(Clone)]
pub(crate) struct SharedHandle(Arc<Mutex<Shared>>);

impl SharedHandle {
    pub(crate) fn new(platform_capabilities: PlatformCapabilities, viewport: Viewport) -> Self {
        Self(Arc::new(Mutex::new(Shared {
            ledger: Ledger::default(),
            commands: Vec::new(),
            // Meshes bend on any graphics card, so that is known before one is found.
            render_capabilities: RenderCapabilities {
                bones: true,
                ..RenderCapabilities::headless("bevy (not started)")
            },
            platform_capabilities,
            input: Vec::new(),
            viewport,
            pointer_capture: None,
            rumbles: Vec::new(),
            exit_requested: false,
            album: Album::default(),
            copies: 0,
            copied: Vec::new(),
            ui_frame: None,
            ui_events: Vec::new(),
        })))
    }

    /// Locks the shared state. A poisoned lock only means another thread
    /// panicked while holding it; the queues inside are still well formed.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Shared> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
