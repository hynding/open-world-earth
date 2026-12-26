//! The platform port, fed by Bevy's window and input events.

use crate::shared::SharedHandle;
use ow_port_platform::{InputEvent, PlatformCapabilities, PlatformPort, Rumble, Viewport};

/// The platform port backed by Bevy's window and input.
pub struct BevyPlatform {
    pub(crate) shared: SharedHandle,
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

    fn rumble(&mut self, rumble: Rumble) {
        self.shared.lock().rumbles.extend(rumble.felt());
    }

    fn request_exit(&mut self) {
        self.shared.lock().exit_requested = true;
    }
}
