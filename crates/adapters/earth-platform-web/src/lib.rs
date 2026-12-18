//! The platform adapter for browsers.
//!
//! It finds out what the browser offers, checks that WebGPU is there (the
//! project draws with WebGPU only) and puts error text on the page. On any
//! target that is not a browser the same functions exist and report that
//! there is no browser, so the workspace builds everywhere.

use ow_port_platform::{PlatformCapabilities, PlatformError};

#[cfg(target_arch = "wasm32")]
mod browser;

/// Describes the browser: processor threads, an estimate of memory, and
/// whether touch is the main input.
pub fn probe() -> PlatformCapabilities {
    #[cfg(target_arch = "wasm32")]
    {
        browser::probe()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        PlatformCapabilities {
            adapter_name: "web (not running in a browser)".to_owned(),
            worker_threads: 1,
            memory_bytes: None,
            local_files: false,
            touch: false,
            browser: false,
        }
    }
}

/// Checks that the browser offers WebGPU.
pub fn require_webgpu() -> Result<(), PlatformError> {
    #[cfg(target_arch = "wasm32")]
    {
        browser::require_webgpu()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Err(PlatformError::Unsupported(
            "WebGPU outside a browser".to_owned(),
        ))
    }
}

/// Shows a message to the person in the page element with the given id, and
/// writes it to the browser console. Does nothing outside a browser.
pub fn show_message(element_id: &str, text: &str) {
    #[cfg(target_arch = "wasm32")]
    browser::show_message(element_id, text);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (element_id, text);
    }
}

/// Sends the text of any later panic to the browser console, where it can be
/// read; without this a panic in a browser is silent. Does nothing outside a
/// browser.
pub fn report_panics_to_console() {
    #[cfg(target_arch = "wasm32")]
    browser::report_panics_to_console();
}
