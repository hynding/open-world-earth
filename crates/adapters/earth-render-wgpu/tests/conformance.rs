#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The thin renderer must pass the same checks as every other adapter of
//! the rendering port. Handles are checked and issued before the graphics
//! device starts, so this runs without one.

use earth_render_wgpu::{WgpuHostConfig, wgpu_adapters};
use ow_conformance::check_render;

#[test]
fn the_render_port_conforms() {
    let (_host, mut render) = wgpu_adapters(WgpuHostConfig::new(1));
    check_render(&mut render).into_result().unwrap();
}
