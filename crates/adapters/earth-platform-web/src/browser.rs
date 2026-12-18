//! The parts that talk to the browser.

use ow_port_platform::{PlatformCapabilities, PlatformError};
use wasm_bindgen::JsValue;

/// The number of bytes in a gibibyte, the unit browsers report memory in.
const BYTES_PER_GIBIBYTE: f64 = 1_073_741_824.0;

/// Reads a property of a JavaScript object, or `None` when it is absent.
fn property(object: &JsValue, name: &str) -> Option<JsValue> {
    let value = js_sys::Reflect::get(object, &JsValue::from_str(name)).ok()?;
    if value.is_undefined() || value.is_null() {
        None
    } else {
        Some(value)
    }
}

pub(crate) fn probe() -> PlatformCapabilities {
    let navigator = web_sys::window().map(|window| window.navigator());
    let navigator_value = navigator.as_ref().map(JsValue::from);
    let worker_threads = navigator
        .as_ref()
        .map(|navigator| navigator.hardware_concurrency())
        .filter(|threads| threads.is_finite() && *threads >= 1.0)
        .map_or(1, |threads| threads as u32);
    // Browsers round this down and cap it, so it is a floor, not a measure.
    let memory_bytes = navigator_value
        .as_ref()
        .and_then(|navigator| property(navigator, "deviceMemory"))
        .and_then(|value| value.as_f64())
        .filter(|gibibytes| gibibytes.is_finite() && *gibibytes > 0.0)
        .map(|gibibytes| (gibibytes * BYTES_PER_GIBIBYTE) as u64);
    let touch = navigator
        .as_ref()
        .is_some_and(|navigator| navigator.max_touch_points() > 0);
    PlatformCapabilities {
        adapter_name: "web browser".to_owned(),
        worker_threads,
        memory_bytes,
        local_files: false,
        touch,
        browser: true,
    }
}

pub(crate) fn require_webgpu() -> Result<(), PlatformError> {
    let has_gpu = web_sys::window()
        .map(|window| JsValue::from(window.navigator()))
        .and_then(|navigator| property(&navigator, "gpu"))
        .is_some();
    if has_gpu {
        Ok(())
    } else {
        Err(PlatformError::Unsupported(
            "WebGPU, which this browser does not offer".to_owned(),
        ))
    }
}

pub(crate) fn show_message(element_id: &str, text: &str) {
    web_sys::console::error_1(&JsValue::from_str(text));
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(element_id));
    if let Some(element) = element {
        element.set_text_content(Some(text));
        // The page hides the element until there is something to say.
        let _ = element.remove_attribute("hidden");
    }
}

pub(crate) fn report_panics_to_console() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&JsValue::from_str(&info.to_string()));
    }));
}
