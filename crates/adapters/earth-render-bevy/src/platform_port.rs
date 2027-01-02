//! The platform port, fed by Bevy's window and input events.

use crate::shared::SharedHandle;
use bevy::clipboard::Clipboard;
use ow_port_platform::{InputEvent, PlatformCapabilities, PlatformPort, Rumble, Viewport};

/// The platform port backed by Bevy's window and input.
pub struct BevyPlatform {
    pub(crate) shared: SharedHandle,
    /// The clipboard, once it was used. On some systems what was copied is there only as
    /// long as this is.
    pub(crate) clipboard: Option<Clipboard>,
}

impl PlatformPort for BevyPlatform {
    fn capabilities(&self) -> PlatformCapabilities {
        self.shared.lock().platform_capabilities.clone()
    }

    fn viewport(&self) -> Viewport {
        self.shared.lock().viewport
    }

    fn poll_input(&mut self) -> Vec<InputEvent> {
        std::mem::take(&mut self.shared.lock().input)
    }

    fn set_pointer_captured(&mut self, captured: bool) {
        self.shared.lock().pointer_capture = Some(captured);
    }

    /// A window knows nothing of tilt. In a browser the platform around this one does.
    fn watch_tilt(&mut self, _watched: bool) {}

    fn rumble(&mut self, rumble: Rumble) {
        self.shared.lock().rumbles.extend(rumble.felt());
    }

    fn copy_text(&mut self, text: &str) -> Result<(), String> {
        self.clipboard
            .get_or_insert_default()
            .set_text(text)
            .map_err(|error| error.to_string())
    }

    fn request_exit(&mut self) {
        self.shared.lock().exit_requested = true;
    }
}
