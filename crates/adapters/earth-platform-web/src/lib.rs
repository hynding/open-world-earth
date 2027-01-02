//! The platform adapter for browsers.
//!
//! It finds out what the browser offers, checks that WebGPU is there (the
//! project draws with WebGPU only), fetches blobs from the web server, keeps
//! saved games and pictures in the browser, reads the page address's parameters, writes
//! logs to the console, puts error text on the page and connects to a
//! session's server by WebSocket or WebTransport, and listens to the
//! player's microphone, reads aloud to them, shakes their gamepads, feels how
//! they tilt their phone and passes files between them and
//! the game. It also
//! runs jobs a little at a time between the frames. On any
//! target that is not a browser the same functions exist and report that
//! there is no browser, so the workspace builds everywhere.

use ow_port_platform::{PlatformCapabilities, PlatformError, Rumble};

#[cfg(target_arch = "wasm32")]
mod browser;
mod console_telemetry;
mod fetch_storage;
mod helpers;
mod kept_files;
mod kept_storage;
mod tab_tasks;
mod web_device;
mod web_files;
mod web_microphone;
mod web_narrator;
mod web_pointer;
mod web_rumble;
mod web_socket_net;
mod web_tilt;
mod web_transport_net;

pub use console_telemetry::ConsoleTelemetry;
pub use fetch_storage::FetchStorage;
pub use kept_files::KeptFiles;
pub use kept_storage::KeptStorage;
pub use tab_tasks::TabTasks;
pub use web_device::{WebDevice, keep_stop_report};
pub use web_files::WebFiles;
pub use web_microphone::WebMicrophone;
pub use web_narrator::WebNarrator;
pub use web_rumble::WebRumble;
pub use web_socket_net::{MAX_MESSAGE_BYTES, SERVER, WebSocketNet};
pub use web_transport_net::WebTransportNet;

/// The value of the parameter `name` in a query string such as
/// `?view=pier&tour=1`, with `%XX` escapes and `+` decoded. A parameter
/// with no value gives an empty string.
pub fn parse_query(search: &str, name: &str) -> Option<String> {
    search
        .trim_start_matches('?')
        .split('&')
        .filter(|pair| !pair.is_empty())
        .find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (key == name).then(|| percent_decode(value))
        })
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(byte) = bytes.get(index).copied() {
        let escaped = (byte == b'%')
            .then(|| text.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(value) => {
                decoded.push(value);
                index += 3;
            }
            None => {
                decoded.push(if byte == b'+' { b' ' } else { byte });
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// The tag of the language the browser is set to, such as "es-MX". Always `None`
/// outside a browser.
pub fn page_language() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        browser::page_language()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// Whether the player told their computer or browser that they want little to move or
/// flash. Always false outside a browser.
pub fn page_is_to_be_calm() -> bool {
    page_matches("(prefers-reduced-motion: reduce)")
}

/// Whether the player told their computer or browser that they want letters to stand out
/// more. Always false outside a browser.
pub fn page_is_to_stand_out() -> bool {
    page_matches("(prefers-contrast: more)") || page_matches("(forced-colors: active)")
}

fn page_matches(query: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        browser::page_matches(query)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = query;
        false
    }
}

/// Whether the player has pressed something so lately that a browser would let the page hold
/// their pointer. Always true outside a browser.
pub(crate) fn has_gesture() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        browser::has_gesture()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        true
    }
}

/// Keeps the screen of a phone or a tablet lit while somebody plays, and for a few minutes after
/// they last touched it. Does nothing outside a browser.
pub fn keep_awake() {
    #[cfg(target_arch = "wasm32")]
    browser::keep_awake();
}

/// Whether the page holds the player's pointer just now. Always false outside a browser.
pub(crate) fn holds_pointer() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        browser::holds_pointer()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

/// The value of the page address's query parameter `name`, if it has one.
/// Always `None` outside a browser.
pub fn query_parameter(name: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        browser::query_parameter(name)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = name;
        None
    }
}

/// The address of the page with some parameters of its query left out and others put
/// in, those as they are, and without what follows its `#`. `None` outside a browser.
pub fn page_link(without: &[&str], with: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        browser::page_link(without, with)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (without, with);
        None
    }
}

/// The query of a page's address with some parameters left out and others put in.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn query_with(search: &str, without: &[&str], with: &str) -> String {
    let kept = search
        .trim_start_matches('?')
        .split('&')
        .filter(|pair| {
            let name = pair.split('=').next().unwrap_or(pair);
            !pair.is_empty() && !without.contains(&name)
        })
        .chain((!with.is_empty()).then_some(with));
    kept.collect::<Vec<_>>().join("&")
}

/// Every letter and sign of a text that could mean something in an address as its
/// bytes, each after a `%`.
pub fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Has the browser copy a text. It answers later: a refusal is told in the console.
fn copy_text(text: &str) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        browser::copy_text(text)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = text;
        Err("there is no browser to copy with".to_owned())
    }
}

/// What follows the `#` in the page's address, if anything does. Always
/// `None` outside a browser.
pub fn page_fragment() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        browser::page_fragment()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// The private number this browser keeps for this site so that a server
/// knows the device again when it rejoins. It is made on first use and
/// kept in the site's local storage. Outside a browser it is always 1.
pub fn device_token() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        browser::device_token()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        1
    }
}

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
            tilt: false,
            browser: false,
        }
    }
}

/// Whether the program runs in a page, and not in a web worker of one.
pub fn is_in_a_page() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window().is_some()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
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

/// The time the browser gives the frame that is being made, which stays as it is until the next
/// one. Outside a browser there is none.
pub(crate) fn frame_number() -> Option<f64> {
    #[cfg(target_arch = "wasm32")]
    {
        browser::frame_time_ms()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// Has the page do something as soon as it is through with what it does now, and says whether
/// it will. Only a browser does.
pub(crate) fn soon(act: Box<dyn FnOnce()>) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        browser::do_soon(wasm_bindgen::closure::Closure::once_into_js(act));
        true
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = act;
        false
    }
}

/// Milliseconds since the page began, by a clock that only goes forward.
/// Outside a browser it counts from the first time it is asked.
pub(crate) fn clock_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        browser::clock_ms()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        BEGAN
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f64()
            * 1000.0
    }
}

/// Shakes every gamepad that can be shaken, in place of whatever it was doing.
/// Does nothing outside a browser.
pub(crate) fn shake(rumble: Rumble) {
    #[cfg(target_arch = "wasm32")]
    browser::shake(
        rumble.strong,
        rumble.weak,
        f64::from(rumble.seconds) * 1000.0,
    );
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = rumble;
    }
}

/// Has the browser say how the device is tilted, or stops that. Does nothing outside one.
pub(crate) fn watch_tilt(watched: bool) {
    #[cfg(target_arch = "wasm32")]
    browser::watch_tilt(watched);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = watched;
    }
}

/// How the device lies, once the browser says so: its angles beta and gamma, and how far the
/// picture is turned on it, in degrees. Always `None` outside a browser.
pub(crate) fn tilt_now() -> Option<[f64; 3]> {
    #[cfg(target_arch = "wasm32")]
    {
        browser::tilt_now()?.try_into().ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// Whether the browser, the player or the device refused to say it since the last time.
pub(crate) fn tilt_refused() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        browser::tilt_refused()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

/// Has `act` done with what the fault has to say when the program stops at one of its own,
/// once that is written to the browser console, in place of what [`report_panics_to_console`] set.
/// Does nothing outside a browser.
pub fn when_it_panics(act: Box<dyn Fn(&str) + Send + Sync>) {
    #[cfg(target_arch = "wasm32")]
    browser::when_it_panics(act);
    #[cfg(not(target_arch = "wasm32"))]
    drop(act);
}

/// Shows the page's button with the given id, which begins the page again, and gives it
/// the focus. `parameter` is what is put in the page's address, or empty for nothing: the
/// page finds it in the button's `data-with`. Does nothing outside a browser.
pub fn show_way_on(element_id: &str, parameter: &str) {
    #[cfg(target_arch = "wasm32")]
    browser::show_way_on(element_id, parameter);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (element_id, parameter);
    }
}

/// Has `act` done each time the page is hidden or closed, when the browser may give the
/// program no further turn. It must be short: nothing that has to be waited for will
/// end. Does nothing outside a browser.
pub fn when_the_page_leaves(act: Box<dyn Fn()>) {
    #[cfg(target_arch = "wasm32")]
    browser::when_the_page_leaves(act);
    #[cfg(not(target_arch = "wasm32"))]
    drop(act);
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

/// Writes a fault to the browser's console, for whoever looks into it. Does nothing elsewhere.
pub fn report_fault_to_console(what: &str) {
    #[cfg(target_arch = "wasm32")]
    browser::report_fault_to_console(what);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = what;
}

#[cfg(test)]
mod tests {
    use super::{escaped, parse_query, query_with};

    #[test]
    fn a_link_to_the_page_keeps_what_is_not_the_players_own() {
        let connect = format!("connect={}", escaped("ws://a:1/?x=y&z"));
        let search = "?tiles=t&name=Ann&connect=ws%3A%2F%2Fb%3A2&tour";
        let query = query_with(search, &["name", "connect"], &connect);
        assert_eq!(
            query,
            "tiles=t&tour&connect=ws%3A%2F%2Fa%3A1%2F%3Fx%3Dy%26z"
        );
        assert_eq!(
            parse_query(&query, "connect").as_deref(),
            Some("ws://a:1/?x=y&z")
        );
        assert_eq!(query_with("", &[], ""), "");
    }

    #[test]
    fn query_parameters_are_found_and_decoded() {
        let search = "?view=34.01%2C-118.5,600,0,-20&tour&quality=high+tier";
        assert_eq!(
            parse_query(search, "view").as_deref(),
            Some("34.01,-118.5,600,0,-20")
        );
        assert_eq!(parse_query(search, "tour").as_deref(), Some(""));
        assert_eq!(parse_query(search, "quality").as_deref(), Some("high tier"));
        assert_eq!(parse_query(search, "missing"), None);
        assert_eq!(parse_query("", "view"), None);
        assert_eq!(parse_query("?a=%zz", "a").as_deref(), Some("%zz"));
    }
}
