//! The loudspeaker of a browser's page. The page's side is `speaker.js`.

use js_sys::Float32Array;
use kira::backend::{Backend, Renderer};
use wasm_bindgen::prelude::{Closure, JsValue, wasm_bindgen};

/// The two sides of what is played.
const CHANNELS: u16 = 2;

#[wasm_bindgen(module = "/src/speaker.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    fn open() -> Result<u32, JsValue>;
    #[wasm_bindgen(js_name = isAwake)]
    fn is_awake_js() -> bool;
    fn play(fill: &Closure<dyn FnMut(Float32Array)>);
}

/// Whether the browser lets the page be heard: not before the player's first press.
pub(crate) fn is_awake() -> bool {
    is_awake_js()
}

/// The page's loudspeaker leaves nothing to choose.
#[derive(Default)]
pub(crate) struct NothingToSet;

/// The page's loudspeaker, of which there is one. It lasts as long as the page.
pub(crate) struct Page;

impl Backend for Page {
    type Settings = NothingToSet;
    type Error = JsValue;

    fn setup(_: NothingToSet, _internal_buffer_size: usize) -> Result<(Self, u32), JsValue> {
        Ok((Self, open()?))
    }

    fn start(&mut self, mut renderer: Renderer) -> Result<(), JsValue> {
        let mut moments = Vec::new();
        let fill = Closure::new(move |out: Float32Array| {
            moments.resize(out.length() as usize, 0.0);
            renderer.on_start_processing();
            renderer.process(&mut moments, CHANNELS);
            out.copy_from(&moments);
        });
        play(&fill);
        // The page keeps it for as long as it is there.
        fill.forget();
        Ok(())
    }
}
