//! What stands beside the thin renderer, which has no window: a
//! platform that reports a size and no input, and the saving of its
//! picture.

use earth_codec_image::{RgbImage, encode_png};
use earth_render_wgpu::Picture;
use ow_port_platform::{InputEvent, PlatformCapabilities, PlatformPort, Rumble, Viewport};

/// A drawing area of a fixed size that nobody touches.
pub(crate) struct StillPlatform {
    /// What this machine offers.
    capabilities: PlatformCapabilities,
    /// The size of the picture.
    viewport: Viewport,
}

impl StillPlatform {
    /// A still drawing area of the given size in pixels on this machine.
    pub(crate) fn new(capabilities: PlatformCapabilities, width_px: u32, height_px: u32) -> Self {
        Self {
            capabilities,
            viewport: Viewport {
                width_px,
                height_px,
                scale_factor: 1.0,
            },
        }
    }
}

impl PlatformPort for StillPlatform {
    fn capabilities(&self) -> PlatformCapabilities {
        self.capabilities.clone()
    }

    fn viewport(&self) -> Viewport {
        self.viewport
    }

    fn poll_input(&mut self) -> Vec<InputEvent> {
        Vec::new()
    }

    fn set_pointer_captured(&mut self, _captured: bool) {}

    fn watch_tilt(&mut self, _watched: bool) {}

    fn rumble(&mut self, _rumble: Rumble) {}

    fn copy_text(&mut self, _text: &str) -> Result<(), String> {
        Err("there is no window to copy from".to_owned())
    }

    fn request_exit(&mut self) {}
}

/// Writes a picture to a PNG file, without its alpha.
pub(crate) fn save_png(picture: &Picture, path: &str) -> Result<(), String> {
    let pixels = picture
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|[r, g, b, _]| [*r, *g, *b])
        .collect();
    let bytes = encode_png(&RgbImage {
        width: picture.width_px,
        height: picture.height_px,
        pixels,
    })
    .map_err(|error| format!("the picture was not encoded: {error}"))?;
    std::fs::write(path, bytes).map_err(|error| format!("{path}: {error}"))
}
