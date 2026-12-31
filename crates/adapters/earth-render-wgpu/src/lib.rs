//! A thin renderer on wgpu.
//!
//! The second adapter of the rendering port, written to show that the
//! port can be served without Bevy. It draws the world viewer and no
//! more: it has no window, no input and no text, and it draws off
//! screen, so what it makes is a picture. [`WgpuRender`] is the
//! rendering port and [`WgpuHost`] the host port; a null platform and a
//! null interface stand beside them.
//!
//! Every render call is checked and recorded at once in plain data. The
//! host hands new meshes and textures to the graphics device after each
//! frame, and draws the scene when a picture is due.
//!
//! What it draws: meshes with normals, colours and one texture, lit by
//! up to [`LIGHTS_MOST`] directional lights and the ambient light, with
//! distance fog, and hot air over the ground. Point and spot lights, shadows, metals and roughness are
//! not drawn. No wgpu type appears in the public interface of this crate.

mod config;
mod gpu;
mod host;
mod scene;
mod shimmer;
mod wait;

pub use config::{Picture, PictureSink, WgpuHostConfig};
pub use gpu::LIGHTS_MOST;
pub use host::{WgpuHost, wgpu_adapters};
pub use scene::WgpuRender;
