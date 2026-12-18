//! The browser client.
//!
//! The page loads this module and it starts by itself: it checks for WebGPU,
//! finds out what the browser offers and runs the same application as the
//! desktop client inside the page's canvas. On other targets the crate is
//! empty apart from the constants, so the workspace builds everywhere.

/// The CSS selector of the canvas the page provides.
pub const CANVAS_SELECTOR: &str = "#world";
/// The id of the page element that shows a message when the world cannot start.
pub const MESSAGE_ELEMENT_ID: &str = "message";

#[cfg(target_arch = "wasm32")]
mod start {
    use super::{CANVAS_SELECTOR, MESSAGE_ELEMENT_ID};
    use earth_composition::single_player_test_scene;
    use earth_platform_web::{probe, report_panics_to_console, require_webgpu, show_message};
    use earth_render_bevy::{BevyHostConfig, bevy_adapters};
    use ow_port_platform::HostPort;
    use wasm_bindgen::prelude::wasm_bindgen;

    /// Called by the browser when the module has loaded.
    #[wasm_bindgen(start)]
    pub fn start() {
        report_panics_to_console();
        if let Err(problem) = require_webgpu() {
            show_message(
                MESSAGE_ELEMENT_ID,
                &format!(
                    "Open World Earth needs WebGPU. {problem}. Try a current version of Chrome, Edge, Firefox or Safari."
                ),
            );
            return;
        }
        let mut config = BevyHostConfig::new("Open World Earth", probe());
        config.canvas_selector = Some(CANVAS_SELECTOR.to_owned());
        let (host, render, platform) = bevy_adapters(config);
        let simulation = single_player_test_scene(Box::new(render), Box::new(platform));
        if let Err(problem) = Box::new(host).run(Box::new(simulation)) {
            show_message(MESSAGE_ELEMENT_ID, &problem.to_string());
        }
    }
}
