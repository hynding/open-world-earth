//! The Bevy adapter.
//!
//! Bevy owns the window, the input devices, the frame loop and the renderer,
//! so this one crate implements three ports with it: [`BevyRender`] for the
//! rendering port, [`BevyPlatform`] for the platform port and [`BevyHost`] for
//! the host port. No Bevy type appears in the public interface of this crate.
//!
//! The core runs inside Bevy's update: each frame the host calls the
//! application's frame handler, which issues render calls. Those calls are
//! checked and given handles at once, queued, and applied to Bevy's own entity
//! store at the end of the same frame.

mod apply;
mod bones;
mod boxes;
mod capture;
mod composing;
mod config;
mod corners;
mod draws;
mod film;
mod finish;
mod grain;
mod host;
mod input;
mod ledger;
mod lettering;
mod nearer;
mod pack;
mod pictures;
mod platform_port;
mod relief;
mod render_port;
mod rumble;
mod sea_clock;
mod sending;
mod shared;
mod sharpness;
mod shimmer;
mod sky;
mod skymirror;
mod smoothing;
mod turns;
mod ui_port;
mod unnamed;
mod water;
mod wind;

pub use composing::{ERRAND as SHADER_ERRAND, compose as compose_shader};
pub use config::{BevyHostConfig, Capture};
pub use host::{BevyHost, bevy_adapters};
pub use platform_port::BevyPlatform;
pub use render_port::{BevyRender, meshes_to_send};
pub use ui_port::BevyUi;
