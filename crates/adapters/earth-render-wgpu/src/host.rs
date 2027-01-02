//! The host port: a frame loop with no window, ending in one picture.

use crate::config::WgpuHostConfig;
use crate::gpu::Gpu;
use crate::scene::{SceneHandle, WgpuRender};
use ow_port_platform::{FrameControl, FrameHandler, HostPort, PlatformError};

/// The host port of the thin renderer: it runs the frames, hands the
/// scene to the graphics device and draws the picture at the end.
pub struct WgpuHost {
    config: WgpuHostConfig,
    scene: SceneHandle,
}

/// Creates the host and the rendering port, which share one scene.
pub fn wgpu_adapters(config: WgpuHostConfig) -> (WgpuHost, WgpuRender) {
    let scene = SceneHandle::new();
    let render = WgpuRender {
        scene: scene.clone(),
    };
    (WgpuHost { config, scene }, render)
}

impl HostPort for WgpuHost {
    fn run(self: Box<Self>, mut handler: Box<dyn FrameHandler>) -> Result<(), PlatformError> {
        let Self { config, scene } = *self;
        let mut gpu =
            Gpu::new(config.width_px, config.height_px).map_err(PlatformError::StartupFailed)?;
        scene.lock().capabilities = gpu.capabilities();
        for _ in 0..config.frames {
            // The scene must not be locked here: the handler calls the
            // port, which locks it.
            let control = handler.frame(config.frame_seconds);
            gpu.sync(&mut scene.lock());
            if control == FrameControl::Exit {
                break;
            }
        }
        let picture = gpu
            .draw(&scene.lock())
            .map_err(PlatformError::StartupFailed)?;
        // The session ends, and says what it has to say, before the
        // picture is handed on.
        drop(handler);
        match config.picture {
            Some(sink) => sink(picture).map_err(PlatformError::StartupFailed),
            None => Ok(()),
        }
    }
}
