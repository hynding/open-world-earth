//! The parts that talk to the browser.

use crate::fetch_storage::Shared;
use crate::kept_files::Part;
use crate::web_microphone::{self, Hearing};
use crate::web_socket_net::Happened;
use ow_port_net::{Delivery, ServerAddress};
use ow_port_platform::{
    MAX_TAKEN, MAX_TAKEN_BYTES, PlatformCapabilities, PlatformError, TakenFile,
};
use ow_port_storage::{StorageError, StorageRequestId, StorageResponse};
use ow_port_telemetry::Severity;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{XmlHttpRequest, XmlHttpRequestResponseType};

/// The number of bytes in a gibibyte, the unit browsers report memory in.
const BYTES_PER_GIBIBYTE: f64 = 1_073_741_824.0;

/// What a phone is taken to have that does not say how much memory it has: as much as the
/// smallest ones whose Safari has WebGPU. A page that takes too much there is thrown away.
const PHONE_MEMORY_BYTES: u64 = 4 * 1_073_741_824;
/// How many threads Safari says a device has that has eight or more, as tablets with much
/// memory do and no phone does. It says four of every other.
const TABLET_THREADS: u32 = 8;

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
    let in_the_hand = page_matches("(hover: none) and (pointer: coarse)");
    let memory_bytes = memory_bytes
        .or_else(|| (in_the_hand && worker_threads < TABLET_THREADS).then_some(PHONE_MEMORY_BYTES));
    let touch = navigator
        .as_ref()
        .is_some_and(|navigator| navigator.max_touch_points() > 0);
    PlatformCapabilities {
        adapter_name: "web browser".to_owned(),
        worker_threads,
        memory_bytes,
        local_files: false,
        touch,
        tilt: may_tilt(),
        browser: true,
    }
}

/// Milliseconds since the page began. A window without the clock gives 0
/// always, with which jobs take one turn after another.
pub(crate) fn clock_ms() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map_or(0.0, |clock| clock.now())
}

/// When the frame that is being made began, by the page's timeline. A browser without one, or a
/// page that is not shown yet, has no answer.
pub(crate) fn frame_time_ms() -> Option<f64> {
    let document = web_sys::window()?.document()?;
    property(&property(&document, "timeline")?, "currentTime")?.as_f64()
}

#[wasm_bindgen(module = "/src/soon.js")]
extern "C" {
    /// Has a function called as soon as the page is through with what it does now.
    #[wasm_bindgen(js_name = doSoon)]
    pub(crate) fn do_soon(act: JsValue);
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

pub(crate) fn report_fault_to_console(what: &str) {
    web_sys::console::error_1(&JsValue::from_str(what));
}

pub(crate) fn when_it_panics(act: Box<dyn Fn(&str) + Send + Sync>) {
    std::panic::set_hook(Box::new(move |info| {
        let what = info.to_string();
        web_sys::console::error_1(&JsValue::from_str(&what));
        act(&what);
    }));
}

#[wasm_bindgen(module = "/src/awake.js")]
extern "C" {
    /// Keeps the screen lit while somebody plays.
    #[wasm_bindgen(js_name = keepAwake)]
    pub(crate) fn keep_awake();
}

#[wasm_bindgen(module = "/src/battery.js")]
extern "C" {
    /// How full the battery is that is run down, or -1 while none is.
    #[wasm_bindgen(js_name = batteryNow)]
    pub(crate) fn battery_now() -> Option<f64>;
}

/// The size of a page of the program's memory, in bytes.
const MEMORY_PAGE_BYTES: u64 = 65_536;

/// What the program has taken of memory, in bytes. It is never given back.
pub(crate) fn memory_bytes() -> u64 {
    core::arch::wasm32::memory_size::<0>() as u64 * MEMORY_PAGE_BYTES
}

pub(crate) fn show_way_on(element_id: &str, parameter: &str) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    // The game may hold the pointer, which is needed for the button now.
    document.exit_pointer_lock();
    let element = document
        .get_element_by_id(element_id)
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(element) = element {
        let _ = element.dataset().set("with", parameter);
        let _ = element.remove_attribute("hidden");
        let _ = element.focus();
    }
}

pub(crate) fn when_the_page_leaves(act: Box<dyn Fn()>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let seen = document.clone();
    let act = Rc::new(act);
    let hidden = Rc::clone(&act);
    // A phone may end a page that is out of sight without another word, so that is
    // when to act; a page that is closed at once may only be told that it goes.
    let on_hidden = Closure::<dyn FnMut()>::new(move || {
        if seen.visibility_state() == web_sys::VisibilityState::Hidden {
            hidden();
        }
    });
    let on_gone = Closure::<dyn FnMut()>::new(move || act());
    let _ = document
        .add_event_listener_with_callback("visibilitychange", on_hidden.as_ref().unchecked_ref());
    let _ = window.add_event_listener_with_callback("pagehide", on_gone.as_ref().unchecked_ref());
    // The page keeps them for as long as it is there.
    on_hidden.forget();
    on_gone.forget();
}

/// The tag of the language the browser is set to.
pub(crate) fn page_language() -> Option<String> {
    web_sys::window()?.navigator().language()
}

/// Whether the page holds the pointer.
pub(crate) fn holds_pointer() -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .is_some_and(|document| document.pointer_lock_element().is_some())
}

/// Whether the player has pressed something so lately that the browser lets the page hold the
/// pointer. A browser that does not say is asked anyway.
pub(crate) fn has_gesture() -> bool {
    web_sys::window()
        .and_then(|window| property(&JsValue::from(window.navigator()), "userActivation"))
        .and_then(|activation| property(&activation, "isActive"))
        .and_then(|is_active| is_active.as_bool())
        .unwrap_or(true)
}

/// Whether the browser says yes to a media query.
pub(crate) fn page_matches(query: &str) -> bool {
    web_sys::window()
        .and_then(|window| window.match_media(query).ok().flatten())
        .is_some_and(|answer| answer.matches())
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
/// HTTP status for a path that is gone for good.
const STATUS_GONE: u16 = 410;
/// HTTP status for a path that may not be read. A store that does not list its files
/// answers this for one that is not there.
const STATUS_FORBIDDEN: u16 = 403;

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
            STATUS_NOT_FOUND | STATUS_GONE | STATUS_FORBIDDEN => {
                Err(StorageError::NotFound(loaded_path.clone()))
            }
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

thread_local! {
    /// The page's open sockets with the callbacks that keep them reporting.
    /// A browser's objects stay on the thread that made them, so the
    /// network adapter holds only a number into this list.
    static SOCKETS: std::cell::RefCell<Vec<Option<OpenSocket>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A browser socket and the callbacks attached to it.
struct OpenSocket {
    socket: web_sys::WebSocket,
    _on_open: Closure<dyn FnMut()>,
    _on_message: Closure<dyn FnMut(web_sys::MessageEvent)>,
    _on_error: Closure<dyn FnMut()>,
    _on_close: Closure<dyn FnMut(web_sys::CloseEvent)>,
}

fn report(shared: &Arc<Mutex<crate::web_socket_net::Shared>>, happened: Happened) {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .report(happened);
}

/// Starts a WebSocket to `address`; what happens to it is reported to
/// `shared`. Gives the socket's number, or `None` when the browser
/// refused to start one (which is reported too).
pub(crate) fn open_socket(
    shared: &Arc<Mutex<crate::web_socket_net::Shared>>,
    address: &str,
) -> Option<u32> {
    let socket = match web_sys::WebSocket::new(address) {
        Ok(socket) => socket,
        Err(error) => {
            report(shared, Happened::Closed(format!("{address}: {error:?}")));
            return None;
        }
    };
    socket.set_binary_type(web_sys::BinaryType::Arraybuffer);
    let on_open = {
        let shared = Arc::clone(shared);
        Closure::<dyn FnMut()>::new(move || report(&shared, Happened::Opened))
    };
    let on_message = {
        let shared = Arc::clone(shared);
        Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
            if let Ok(buffer) = event.data().dyn_into::<js_sys::ArrayBuffer>() {
                let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
                report(&shared, Happened::Arrived(bytes));
            }
        })
    };
    let on_error = {
        let shared = Arc::clone(shared);
        let address = address.to_owned();
        Closure::<dyn FnMut()>::new(move || {
            let why = format!("{address}: the connection failed");
            report(&shared, Happened::Closed(why));
        })
    };
    let on_close = {
        let shared = Arc::clone(shared);
        Closure::<dyn FnMut(web_sys::CloseEvent)>::new(move |event: web_sys::CloseEvent| {
            let reason = event.reason();
            let why = if reason.is_empty() {
                format!("the connection closed (code {})", event.code())
            } else {
                reason
            };
            report(&shared, Happened::Closed(why));
        })
    };
    socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
    socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    socket.set_onerror(Some(on_error.as_ref().unchecked_ref()));
    socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));
    let open = OpenSocket {
        socket,
        _on_open: on_open,
        _on_message: on_message,
        _on_error: on_error,
        _on_close: on_close,
    };
    SOCKETS.with_borrow_mut(|sockets| {
        sockets.push(Some(open));
        u32::try_from(sockets.len() - 1).ok()
    })
}

/// Sends one binary message on a socket.
///
/// With `most_waiting` it is thrown away when more bytes than that have yet to go
/// out.
pub(crate) fn send_on_socket(
    number: u32,
    bytes: &[u8],
    most_waiting: Option<u32>,
) -> Result<(), String> {
    SOCKETS.with_borrow(|sockets| {
        let open = sockets
            .get(number as usize)
            .and_then(Option::as_ref)
            .ok_or_else(|| "the connection is closed".to_owned())?;
        if most_waiting.is_some_and(|most| open.socket.buffered_amount() > most) {
            return Ok(());
        }
        open.socket
            .send_with_u8_array(bytes)
            .map_err(|error| format!("{error:?}"))
    })
}

/// Closes a socket and lets go of its callbacks.
pub(crate) fn close_socket(number: u32) {
    let open =
        SOCKETS.with_borrow_mut(|sockets| sockets.get_mut(number as usize).and_then(Option::take));
    if let Some(open) = open {
        open.socket.set_onopen(None);
        open.socket.set_onmessage(None);
        open.socket.set_onerror(None);
        open.socket.set_onclose(None);
        let _ = open.socket.close();
    }
}

#[wasm_bindgen(module = "/src/web_transport.js")]
extern "C" {
    #[wasm_bindgen(js_name = webTransportIsHere)]
    fn web_transport_is_here() -> bool;

    type TransportSession;
    #[wasm_bindgen(constructor, catch)]
    fn new(
        url: &str,
        hash: Option<Vec<u8>>,
        opened: &Closure<dyn FnMut()>,
        arrived: &Closure<dyn FnMut(Vec<u8>, bool)>,
        closed: &Closure<dyn FnMut(String)>,
    ) -> Result<TransportSession, JsValue>;
    #[wasm_bindgen(method)]
    fn send(this: &TransportSession, bytes: &[u8], reliable: bool);
    #[wasm_bindgen(method)]
    fn close(this: &TransportSession);
}

thread_local! {
    /// The page's open WebTransport sessions, kept as [`SOCKETS`] are.
    static SESSIONS: std::cell::RefCell<Vec<Option<OpenSession>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A browser session and the callbacks attached to it.
struct OpenSession {
    session: TransportSession,
    _on_open: Closure<dyn FnMut()>,
    _on_message: Closure<dyn FnMut(Vec<u8>, bool)>,
    _on_close: Closure<dyn FnMut(String)>,
}

/// Starts a WebTransport session with a server; what happens to it is
/// reported to `shared`. Gives the session's number, or `None` when the
/// browser would not start one (which is reported too).
pub(crate) fn open_session(
    shared: &Arc<Mutex<crate::web_socket_net::Shared>>,
    address: &ServerAddress,
) -> Option<u32> {
    if !web_transport_is_here() {
        let why = "this browser cannot join encrypted games; Chrome, Firefox and Safari 26.4 can"
            .to_owned();
        report(shared, Happened::Closed(why));
        return None;
    }
    let on_open = {
        let shared = Arc::clone(shared);
        Closure::<dyn FnMut()>::new(move || report(&shared, Happened::Opened))
    };
    let on_message = {
        let shared = Arc::clone(shared);
        Closure::<dyn FnMut(Vec<u8>, bool)>::new(move |bytes: Vec<u8>, reliable: bool| {
            let delivery = if reliable {
                Delivery::ReliableOrdered
            } else {
                Delivery::Unreliable
            };
            report(&shared, Happened::Message(delivery, bytes));
        })
    };
    let on_close = {
        let shared = Arc::clone(shared);
        Closure::<dyn FnMut(String)>::new(move |why: String| {
            report(&shared, Happened::Closed(why));
        })
    };
    let session = TransportSession::new(
        &format!("https://{}/", address.machine()),
        address.certificate.map(|hash| hash.0.to_vec()),
        &on_open,
        &on_message,
        &on_close,
    );
    let session = match session {
        Ok(session) => session,
        Err(error) => {
            report(shared, Happened::Closed(format!("{address}: {error:?}")));
            return None;
        }
    };
    let open = OpenSession {
        session,
        _on_open: on_open,
        _on_message: on_message,
        _on_close: on_close,
    };
    SESSIONS.with_borrow_mut(|sessions| {
        sessions.push(Some(open));
        u32::try_from(sessions.len() - 1).ok()
    })
}

/// Sends one message on a session. A session that has ended loses it, and
/// has reported that it ended.
pub(crate) fn send_on_session(number: u32, bytes: &[u8], reliable: bool) {
    SESSIONS.with_borrow(|sessions| {
        if let Some(open) = sessions.get(number as usize).and_then(Option::as_ref) {
            open.session.send(bytes, reliable);
        }
    });
}

/// Closes a session, which reports nothing more, and lets go of its
/// callbacks.
pub(crate) fn close_session(number: u32) {
    let open = SESSIONS
        .with_borrow_mut(|sessions| sessions.get_mut(number as usize).and_then(Option::take));
    if let Some(open) = open {
        open.session.close();
    }
}

#[wasm_bindgen(module = "/src/narrator.js")]
extern "C" {
    /// Whether this browser can read text aloud.
    #[wasm_bindgen(js_name = canNarrate)]
    pub(crate) fn can_narrate() -> bool;
    /// Reads text aloud in place of what is being read, at `times` the usual speed.
    pub(crate) fn narrate(text: &str, times: f64, language: &str);
    /// Whether something is being read.
    #[wasm_bindgen(js_name = isNarrating)]
    pub(crate) fn is_narrating() -> bool;
    /// Stops reading.
    #[wasm_bindgen(js_name = stopNarrating)]
    pub(crate) fn stop_narrating();
}

#[wasm_bindgen(module = "/src/rumble.js")]
extern "C" {
    /// Shakes the gamepads for so many milliseconds, each motor from 0 to 1.
    pub(crate) fn shake(strong: f32, weak: f32, ms: f64);
}

#[wasm_bindgen(module = "/src/tilt.js")]
extern "C" {
    /// Begins to listen to how the device is tilted, or stops.
    #[wasm_bindgen(js_name = watchTilt)]
    pub(crate) fn watch_tilt(watched: bool);
    /// Beta, gamma and how far the picture is turned, in degrees, once they are known.
    #[wasm_bindgen(js_name = tiltNow)]
    pub(crate) fn tilt_now() -> Option<Vec<f64>>;
    /// Whether it was refused since this was last asked.
    #[wasm_bindgen(js_name = tiltRefused)]
    pub(crate) fn tilt_refused() -> bool;
    /// Whether this is a device in the hands that may say how it lies.
    #[wasm_bindgen(js_name = mayTilt)]
    fn may_tilt() -> bool;
}

#[wasm_bindgen(module = "/src/files.js")]
extern "C" {
    /// Has the browser download a file of this name.
    #[wasm_bindgen(js_name = giveFile, catch)]
    fn give_file_js(name: &str, bytes: &[u8]) -> Result<(), JsValue>;
    /// Shows the player their files to choose from.
    #[wasm_bindgen(js_name = askForFiles)]
    fn ask_for_files_js(
        ending: &str,
        most: u32,
        largest_bytes: u32,
        came: &Closure<dyn FnMut(String, Vec<u8>)>,
    );
}

/// Has the browser download a file of this name, or says why it did not.
pub(crate) fn give_file(name: &str, bytes: &[u8]) -> Result<(), String> {
    give_file_js(name, bytes).map_err(|error| format!("{error:?}"))
}

/// Shows the player their files to choose from; those they choose are put in
/// `taken` once they are read.
pub(crate) fn ask_for_files(ending: &str, taken: &Arc<Mutex<Vec<TakenFile>>>) {
    thread_local! {
        /// What the page calls with each file: kept, as a player may choose late.
        static CAME: std::cell::RefCell<Option<Closure<dyn FnMut(String, Vec<u8>)>>> =
            const { std::cell::RefCell::new(None) };
    }
    let taken = Arc::clone(taken);
    let came = Closure::<dyn FnMut(String, Vec<u8>)>::new(move |name: String, bytes: Vec<u8>| {
        let mut taken = taken.lock().unwrap_or_else(PoisonError::into_inner);
        taken.push(TakenFile { name, bytes });
    });
    ask_for_files_js(ending, MAX_TAKEN as u32, MAX_TAKEN_BYTES as u32, &came);
    CAME.set(Some(came));
}

#[wasm_bindgen(module = "/src/kept_files.js")]
extern "C" {
    /// Reads a file the browser keeps.
    #[wasm_bindgen(js_name = readKeptFile)]
    fn read_kept_file_js(path: &str, done: JsValue);
    /// Has the browser keep a file.
    #[wasm_bindgen(js_name = keepFile)]
    fn keep_file_js(path: &str, bytes: js_sys::Uint8Array, done: JsValue);
}

/// Has the page call back once with bytes and what went wrong, either of which may be missing,
/// and puts what `read` makes of the bytes among the answers.
fn answered(
    shared: &Arc<Mutex<Shared>>,
    id: StorageRequestId,
    path: &str,
    read: impl FnOnce(Option<Vec<u8>>) -> Result<Vec<u8>, StorageError> + 'static,
) -> JsValue {
    let (shared, path) = (Arc::clone(shared), path.to_owned());
    Closure::once_into_js(move |bytes: Option<Vec<u8>>, problem: Option<String>| {
        let result = match problem {
            Some(problem) if problem.to_lowercase().contains("quota") => Err(StorageError::Full),
            Some(problem) => Err(StorageError::Io(format!("{path}: {problem}"))),
            None => read(bytes),
        };
        finish(&shared, id, &path, result);
    })
}

/// Reads a file the browser keeps, or a part of it.
pub(crate) fn read_kept_file(
    shared: &Arc<Mutex<Shared>>,
    id: StorageRequestId,
    path: &str,
    part: Part,
) -> Result<(), StorageError> {
    let missing = StorageError::NotFound(path.to_owned());
    let done = answered(shared, id, path, move |bytes| {
        bytes.map(|bytes| part.of(bytes)).ok_or(missing)
    });
    read_kept_file_js(path, done);
    Ok(())
}

/// Has the browser keep a file.
pub(crate) fn keep_file(
    shared: &Arc<Mutex<Shared>>,
    id: StorageRequestId,
    path: &str,
    bytes: &[u8],
) -> Result<(), StorageError> {
    let done = answered(shared, id, path, |_| Ok(Vec::new()));
    keep_file_js(path, js_sys::Uint8Array::from(bytes), done);
    Ok(())
}

#[wasm_bindgen(module = "/src/microphone.js")]
extern "C" {
    type Microphone;
    #[wasm_bindgen(constructor)]
    fn new(
        opened: &Closure<dyn FnMut(f64)>,
        heard: &Closure<dyn FnMut(Vec<f32>)>,
        failed: &Closure<dyn FnMut(String)>,
    ) -> Microphone;
    #[wasm_bindgen(method)]
    fn close(this: &Microphone);
}

/// The microphone while it is open, and the callbacks attached to it.
struct OpenMicrophone {
    microphone: Microphone,
    _opened: Closure<dyn FnMut(f64)>,
    _heard: Closure<dyn FnMut(Vec<f32>)>,
    _failed: Closure<dyn FnMut(String)>,
}

thread_local! {
    /// The page's one microphone, while it is open.
    static MICROPHONE: std::cell::RefCell<Option<OpenMicrophone>> =
        const { std::cell::RefCell::new(None) };
}

/// Asks the browser for the microphone; what comes of it and what is heard
/// is put in `hearing`.
pub(crate) fn open_microphone(hearing: &Arc<Mutex<Hearing>>) {
    close_microphone();
    let opened = {
        let hearing = Arc::clone(hearing);
        Closure::<dyn FnMut(f64)>::new(move |rate_hz: f64| {
            web_microphone::lock(&hearing).opened(rate_hz);
        })
    };
    let heard = {
        let hearing = Arc::clone(hearing);
        Closure::<dyn FnMut(Vec<f32>)>::new(move |samples: Vec<f32>| {
            web_microphone::lock(&hearing).heard(&samples);
        })
    };
    let failed = {
        let hearing = Arc::clone(hearing);
        Closure::<dyn FnMut(String)>::new(move |why: String| {
            web_microphone::lock(&hearing).failed(why);
        })
    };
    let open = OpenMicrophone {
        microphone: Microphone::new(&opened, &heard, &failed),
        _opened: opened,
        _heard: heard,
        _failed: failed,
    };
    MICROPHONE.with_borrow_mut(|held| *held = Some(open));
}

/// Gives the microphone back to the browser.
pub(crate) fn close_microphone() {
    if let Some(open) = MICROPHONE.with_borrow_mut(Option::take) {
        open.microphone.close();
    }
}

/// The page's address with some parameters left out and others put in.
pub(crate) fn page_link(without: &[&str], with: &str) -> Option<String> {
    let location = web_sys::window()?.location();
    let page = format!("{}{}", location.origin().ok()?, location.pathname().ok()?);
    let query = crate::query_with(&location.search().ok()?, without, with);
    Some(format!("{page}?{query}"))
}

/// Calls the method `name` of a JavaScript object.
fn method(object: &JsValue, name: &str, arguments: &[&JsValue]) -> Option<JsValue> {
    let function: js_sys::Function = property(object, name)?.dyn_into().ok()?;
    let list = js_sys::Array::new();
    for argument in arguments {
        list.push(argument);
    }
    js_sys::Reflect::apply(&function, object, &list).ok()
}

/// Has the browser copy a text, by a field put on the page for a moment. That is the old
/// way, and says at once whether it was done, but some browsers allow it only in the very
/// handler of a key press. `None` where it was not done.
fn copy_by_field(words: &JsValue) -> Option<()> {
    let document = web_sys::window()?.document()?;
    // The keys go on to whatever had them before.
    let had_keys = property(&document, "activeElement");
    let field: JsValue = document.create_element("textarea").ok()?.into();
    js_sys::Reflect::set(&field, &JsValue::from_str("value"), words).ok()?;
    let body = property(&document, "body")?;
    method(&body, "appendChild", &[&field]);
    method(&field, "select", &[]);
    let copied = method(&document, "execCommand", &[&JsValue::from_str("copy")]);
    method(&field, "remove", &[]);
    if let Some(had_keys) = had_keys {
        method(&had_keys, "focus", &[]);
    }
    copied.filter(JsValue::is_truthy).map(|_| ())
}

/// Has the browser copy a text. Where the old way is refused the new one is asked, which
/// answers later; there is that only for a page that came over `https` or from this
/// computer.
pub(crate) fn copy_text(text: &str) -> Result<(), String> {
    let words = JsValue::from_str(text);
    if copy_by_field(&words).is_some() {
        return Ok(());
    }
    let navigator = web_sys::window().map(|window| JsValue::from(window.navigator()));
    let asked = navigator
        .and_then(|navigator| property(&navigator, "clipboard"))
        .and_then(|clipboard| method(&clipboard, "writeText", &[&words]))
        .ok_or("this browser lets the page copy nothing")?;
    let told = Closure::once_into_js(|why: JsValue| {
        console_log(Severity::Warning, "the browser did not copy a text:");
        web_sys::console::warn_1(&why);
    });
    method(&asked, "catch", &[&told]);
    Ok(())
}

/// What follows the `#` in the page's address.
pub(crate) fn page_fragment() -> Option<String> {
    let hash = web_sys::window()?.location().hash().ok()?;
    let fragment = hash.trim_start_matches('#');
    (!fragment.is_empty()).then(|| fragment.to_owned())
}

/// The text this browser keeps for this site under `name`.
pub(crate) fn kept_text(name: &str) -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok().flatten()?;
    storage.get_item(name).ok().flatten()
}

/// Has this browser keep `text` for this site under `name`.
pub(crate) fn keep_text(name: &str, text: &str) -> Result<(), StorageError> {
    let storage = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .ok_or_else(|| StorageError::Io("this browser keeps nothing for the page".to_owned()))?;
    // It refuses for nothing else.
    storage.set_item(name, text).map_err(|_| StorageError::Full)
}

/// How many characters this browser keeps for this site, names and texts together.
pub(crate) fn kept_chars() -> u64 {
    let storage = web_sys::window().and_then(|window| window.local_storage().ok().flatten());
    let Some(storage) = storage else {
        return 0;
    };
    let names = (0..storage.length().unwrap_or(0)).filter_map(|at| storage.key(at).ok().flatten());
    names
        .map(|name| {
            let text = storage.get_item(&name).ok().flatten();
            (name.len() + text.map_or(0, |text| text.len())) as u64
        })
        .sum()
}

/// The number this browser keeps for this site so that a server knows the
/// device again, made on first use. Private browsing may refuse to keep
/// it; then every visit gets a new one.
pub(crate) fn device_token() -> u64 {
    const KEY: &str = "open-world-earth.device-token";
    let storage = web_sys::window().and_then(|window| window.local_storage().ok().flatten());
    let kept = storage
        .as_ref()
        .and_then(|storage| storage.get_item(KEY).ok().flatten())
        .and_then(|text| text.parse::<u64>().ok())
        .filter(|token| *token != 0);
    if let Some(token) = kept {
        return token;
    }
    // Two draws of 2^26 each: 52 bits, which a JavaScript number holds.
    let draw = || (js_sys::Math::random() * 67_108_864.0) as u64;
    let token = ((draw() << 26) | draw()).max(1);
    if let Some(storage) = storage {
        let _ = storage.set_item(KEY, &token.to_string());
    }
    token
}
