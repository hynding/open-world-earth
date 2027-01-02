//! Copies of the program beside the page that run errands.

/// Something that runs errands apart from the page.
pub(crate) trait Helpers: Send {
    /// Whether there are any to send errands to.
    fn are_there(&self) -> bool;
    /// Sends an errand off by a number. The larger its priority, the sooner it
    /// is done.
    fn send(&mut self, id: u64, priority: f32, name: &str, input: Vec<u8>);
    /// The number of an errand that has come back and what came of it, or
    /// `None` in its place when nobody could do it.
    fn take(&mut self) -> Option<(u64, Option<Vec<u8>>)>;
}

/// The page's web workers.
#[cfg(target_arch = "wasm32")]
pub(crate) struct WorkerHelpers;

#[cfg(target_arch = "wasm32")]
mod js {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(module = "/src/helper.js")]
    extern "C" {
        /// An errand that has come back.
        pub(super) type Finished;
        #[wasm_bindgen(method, getter)]
        pub(super) fn id(this: &Finished) -> f64;
        #[wasm_bindgen(method, getter)]
        pub(super) fn output(this: &Finished) -> Option<Vec<u8>>;

        pub(super) fn start_helpers(module: &JsValue, main: &str, count: u32);
        pub(super) fn helper_count() -> u32;
        pub(super) fn send_errand(id: f64, priority: f32, name: &str, input: Vec<u8>);
        pub(super) fn take_errand() -> Option<Finished>;
    }
}

#[cfg(target_arch = "wasm32")]
impl WorkerHelpers {
    /// Starts so many workers that run this program, whose script is at `main`
    /// as seen from the page.
    pub(crate) fn start(main: &str, count: u32) -> Self {
        js::start_helpers(&wasm_bindgen::module(), main, count);
        Self
    }
}

#[cfg(target_arch = "wasm32")]
impl Helpers for WorkerHelpers {
    fn are_there(&self) -> bool {
        js::helper_count() > 0
    }

    fn send(&mut self, id: u64, priority: f32, name: &str, input: Vec<u8>) {
        js::send_errand(id as f64, priority, name, input);
    }

    fn take(&mut self) -> Option<(u64, Option<Vec<u8>>)> {
        js::take_errand().map(|finished| (finished.id() as u64, finished.output()))
    }
}
