//! The parts that talk to the browser.

use crate::fetch_storage::Shared;
use ow_port_platform::{PlatformCapabilities, PlatformError};
use ow_port_storage::{StorageError, StorageRequestId, StorageResponse};
use ow_port_telemetry::Severity;
use std::sync::{Arc, Mutex, PoisonError};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{XmlHttpRequest, XmlHttpRequestResponseType};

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

/// The value of the page address's query parameter `name`, if it has one.
pub(crate) fn query_parameter(name: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    crate::parse_query(&search, name)
}

pub(crate) fn console_log(severity: Severity, line: &str) {
    let line = JsValue::from_str(line);
    match severity {
        Severity::Error => web_sys::console::error_1(&line),
        Severity::Warning => web_sys::console::warn_1(&line),
        Severity::Debug | Severity::Info => web_sys::console::log_1(&line),
    }
}

/// HTTP status for a whole body.
const STATUS_OK: u16 = 200;
/// HTTP status for the part of a body that was asked for.
const STATUS_PARTIAL: u16 = 206;
/// HTTP status for a path with nothing at it.
const STATUS_NOT_FOUND: u16 = 404;

fn finish(
    shared: &Arc<Mutex<Shared>>,
    id: StorageRequestId,
    path: &str,
    result: Result<Vec<u8>, StorageError>,
) {
    let mut shared = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let result = if shared.cancelled.remove(&id) {
        Err(StorageError::Cancelled)
    } else {
        result
    };
    shared.finished.push(StorageResponse {
        id,
        path: path.to_owned(),
        result,
    });
}

/// Starts fetching `url`. The answer is pushed to `shared` when the browser
/// has it. `range` is an offset and a length in bytes.
pub(crate) fn fetch(
    shared: &Arc<Mutex<Shared>>,
    id: StorageRequestId,
    path: &str,
    url: &str,
    range: Option<(u64, u64)>,
) {
    let fail = |why: String| finish(shared, id, path, Err(StorageError::Io(why)));
    let describe = |error: JsValue| format!("{path}: {error:?}");
    let request = match XmlHttpRequest::new() {
        Ok(request) => request,
        Err(error) => return fail(describe(error)),
    };
    if let Err(error) = request.open_with_async("GET", url, true) {
        return fail(describe(error));
    }
    request.set_response_type(XmlHttpRequestResponseType::Arraybuffer);
    if let Some((offset, length)) = range.filter(|(_, length)| *length > 0) {
        let last = offset.saturating_add(length - 1);
        if let Err(error) = request.set_request_header("Range", &format!("bytes={offset}-{last}")) {
            return fail(describe(error));
        }
    }

    let (loaded_request, loaded_shared, loaded_path) =
        (request.clone(), Arc::clone(shared), path.to_owned());
    let on_load = Closure::once_into_js(move || {
        let status = loaded_request.status().unwrap_or(0);
        let result = match status {
            STATUS_OK | STATUS_PARTIAL => match loaded_request.response() {
                Ok(body) if !body.is_null() && !body.is_undefined() => {
                    let bytes = js_sys::Uint8Array::new(&body).to_vec();
                    // A server that ignores the range sends the whole body.
                    Ok(match range {
                        Some((offset, length)) if status == STATUS_OK => {
                            let start = usize::try_from(offset)
                                .unwrap_or(usize::MAX)
                                .min(bytes.len());
                            let end = start
                                .saturating_add(usize::try_from(length).unwrap_or(usize::MAX))
                                .min(bytes.len());
                            bytes
                                .get(start..end)
                                .map(<[u8]>::to_vec)
                                .unwrap_or_default()
                        }
                        _ => bytes,
                    })
                }
                _ => Err(StorageError::Io(format!("{loaded_path}: empty response"))),
            },
            STATUS_NOT_FOUND => Err(StorageError::NotFound(loaded_path.clone())),
            other => Err(StorageError::Io(format!(
                "{loaded_path}: HTTP status {other}"
            ))),
        };
        finish(&loaded_shared, id, &loaded_path, result);
    });
    request.set_onload(Some(on_load.unchecked_ref()));

    let (failed_shared, failed_path) = (Arc::clone(shared), path.to_owned());
    let on_error = Closure::once_into_js(move || {
        let why = format!("{failed_path}: the request did not complete");
        finish(&failed_shared, id, &failed_path, Err(StorageError::Io(why)));
    });
    request.set_onerror(Some(on_error.unchecked_ref()));

    if let Err(error) = request.send() {
        fail(describe(error));
    }
}
