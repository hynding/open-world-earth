//! How to start the Bevy host.

use ow_port_platform::PlatformCapabilities;

/// A request to save one frame as a PNG and then close, for automated checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    /// The frame to capture, counted from the first drawn frame.
    pub after_frames: u32,
    /// Where to write the PNG.
    pub path: String,
}

/// Settings for the window and the frame loop.
#[derive(Debug, Clone, PartialEq)]
pub struct BevyHostConfig {
    /// The window title.
    pub title: String,
    /// The starting width of the window in logical pixels.
    pub width_px: u32,
    /// The starting height of the window in logical pixels.
    pub height_px: u32,
    /// In a browser, the CSS selector of the canvas to draw into.
    pub canvas_selector: Option<String>,
    /// What the device offers, as found by a platform adapter. The Bevy
    /// adapter cannot discover threads or memory itself.
    pub platform: PlatformCapabilities,
    /// Report every frame as this many seconds long instead of measuring real
    /// time. Used with [`Capture`] so that an automated run is repeatable.
    pub fixed_frame_seconds: Option<f64>,
    /// Save one frame and close.
    pub capture: Option<Capture>,
    /// The folder for the pictures the player takes. It is made when the
    /// first is taken. A browser needs none: it downloads them.
    pub pictures: Option<std::path::PathBuf>,
}

impl BevyHostConfig {
    /// Settings for a window with the given title on the given device.
    pub fn new(title: &str, platform: PlatformCapabilities) -> Self {
        Self {
            title: title.to_owned(),
            width_px: 1280,
            height_px: 720,
            canvas_selector: None,
            platform,
            fixed_frame_seconds: None,
            capture: None,
            pictures: None,
        }
    }
}
