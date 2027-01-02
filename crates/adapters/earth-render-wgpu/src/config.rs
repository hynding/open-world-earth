//! How to start the host.

use std::fmt;

/// One drawn frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Width in pixels.
    pub width_px: u32,
    /// Height in pixels.
    pub height_px: u32,
    /// The pixels, row by row from the top, as red, green, blue and
    /// alpha bytes with colour stored on the sRGB curve.
    pub rgba: Vec<u8>,
}

/// What is done with the picture once it is drawn.
pub type PictureSink = Box<dyn FnOnce(Picture) -> Result<(), String> + Send>;

/// Settings for the frame loop and the picture.
pub struct WgpuHostConfig {
    /// The width of the picture in pixels.
    pub width_px: u32,
    /// The height of the picture in pixels.
    pub height_px: u32,
    /// How long every frame is reported to last, in seconds. Nothing is
    /// shown as it runs, so there is no real time to keep.
    pub frame_seconds: f64,
    /// How many frames to run before the picture is drawn and the loop
    /// ends.
    pub frames: u32,
    /// Where the picture goes. With none, the frames run, the scene is
    /// still drawn once, and the picture is dropped.
    pub picture: Option<PictureSink>,
}

impl WgpuHostConfig {
    /// A 1280 by 720 picture after `frames` frames of a tenth of a second.
    pub fn new(frames: u32) -> Self {
        Self {
            width_px: 1280,
            height_px: 720,
            frame_seconds: 0.1,
            frames,
            picture: None,
        }
    }
}

impl fmt::Debug for WgpuHostConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WgpuHostConfig")
            .field("width_px", &self.width_px)
            .field("height_px", &self.height_px)
            .field("frame_seconds", &self.frame_seconds)
            .field("frames", &self.frames)
            .field("picture", &self.picture.is_some())
            .finish()
    }
}
