#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The thin renderer draws: a lit square in front of the camera comes
//! out in its own colour, the sky around it in the clear colour, and a
//! square hidden by a nearer one is not seen.

use earth_render_wgpu::{Picture, WgpuHostConfig, wgpu_adapters};
use ow_math::{DVec3, Quat, Transform, Vec3};
use ow_port_platform::{FrameControl, FrameHandler, HostPort};
use ow_port_render::{
    CameraDesc, EnvironmentDesc, InstanceDesc, LightDesc, LightKind, MAX_PLUMES, MaterialDesc,
    MeshData, Plume, Projection, RenderPort, Shimmer, TextureData, TextureFormat,
};
use std::sync::mpsc;

/// A place far from the world's origin, where 32 bits alone would not
/// keep a metre apart.
const FAR_AWAY: DVec3 = DVec3::new(6_378_137.0, 2_000_000.0, -3_000_000.0);

/// A two metre square facing +Z.
fn square() -> MeshData {
    MeshData {
        positions: vec![
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ],
        uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..MeshData::default()
    }
}

/// Builds the scene on the first frame.
struct Scene {
    render: Box<dyn RenderPort>,
    built: bool,
}

impl FrameHandler for Scene {
    fn frame(&mut self, _elapsed_seconds: f64) -> FrameControl {
        if self.built {
            return FrameControl::Continue;
        }
        self.built = true;
        let render = &mut self.render;
        assert!(render.capabilities().draws_pixels);
        let mesh = render.create_mesh(square()).unwrap();
        let red = render
            .create_material(MaterialDesc {
                unlit: true,
                ..MaterialDesc::colored([1.0, 0.0, 0.0, 1.0])
            })
            .unwrap();
        let green = render
            .create_material(MaterialDesc::colored([0.0, 1.0, 0.0, 1.0]))
            .unwrap();
        // Blue on the left half and white on the right.
        let texture = render
            .create_texture(TextureData {
                width: 2,
                height: 1,
                format: TextureFormat::Rgba8Srgb,
                pixels: vec![0, 0, 255, 255, 255, 255, 255, 255],
                repeat: false,
            })
            .unwrap();
        let textured = render
            .create_material(MaterialDesc {
                unlit: true,
                base_color_texture: Some(texture),
                ..MaterialDesc::default()
            })
            .unwrap();
        let at = |x: f64, z: f64| Transform {
            translation: FAR_AWAY + DVec3::new(x, 0.0, z),
            ..Transform::IDENTITY
        };
        // A red square on the left with a lit green one behind it, which
        // it hides but for the green one's right edge; a textured square
        // on the right.
        render
            .spawn_instance(InstanceDesc::new(mesh, red, at(-2.0, -10.0)))
            .unwrap();
        render
            .spawn_instance(InstanceDesc::new(mesh, green, at(-1.0, -10.5)))
            .unwrap();
        render
            .spawn_instance(InstanceDesc::new(mesh, textured, at(3.0, -10.0)))
            .unwrap();
        render
            .spawn_light(LightDesc {
                kind: LightKind::Directional {
                    illuminance_lux: 100_000.0,
                },
                color: [1.0, 1.0, 1.0],
                // Shining along -Z, straight onto the squares.
                transform: Transform::IDENTITY,
                shadows_to_m: 0.0,
                mask: None,
            })
            .unwrap();
        render.set_camera(CameraDesc {
            transform: Transform {
                translation: FAR_AWAY,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
            },
            ..CameraDesc::default()
        });
        render.set_environment(EnvironmentDesc {
            clear_color: [0.0, 0.0, 0.0],
            ..EnvironmentDesc::default()
        });
        FrameControl::Continue
    }
}

fn pixel(picture: &Picture, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * picture.width_px + x) * 4) as usize;
    picture.rgba[at..at + 4].try_into().unwrap()
}

#[test]
fn a_small_scene_is_drawn_as_it_should_look() {
    let mut config = WgpuHostConfig::new(2);
    config.width_px = 640;
    config.height_px = 360;
    let (sender, receiver) = mpsc::channel();
    config.picture = Some(Box::new(move |picture| {
        sender.send(picture).map_err(|error| error.to_string())
    }));
    let (host, render) = wgpu_adapters(config);
    Box::new(host)
        .run(Box::new(Scene {
            render: Box::new(render),
            built: false,
        }))
        .unwrap();
    let picture = receiver.recv().unwrap();
    assert_eq!((picture.width_px, picture.height_px), (640, 360));
    assert_eq!(picture.rgba.len(), 640 * 360 * 4);

    // The camera sees 60 degrees upwards of 360 pixels: at 10 m one metre
    // is about 31 pixels, and the middle of the picture is (320, 180).
    // The sky, above everything.
    assert_eq!(pixel(&picture, 320, 20), [0, 0, 0, 255]);
    // The red square, drawn at full brightness.
    assert_eq!(pixel(&picture, 258, 180), [255, 0, 0, 255]);
    // Where the red square hides the green one behind it.
    assert_eq!(pixel(&picture, 275, 180), [255, 0, 0, 255]);
    // The green square's right edge, lit: green and nothing else.
    let [r, g, b, _] = pixel(&picture, 305, 180);
    assert!(g > 100 && r == 0 && b == 0, "lit green was {r} {g} {b}");
    // The textured square: blue on its left, white on its right.
    let [r, _, b, _] = pixel(&picture, 395, 180);
    assert!(b > 200 && r < 60, "the left of the texture was {r} {b}");
    let [r, g, b, _] = pixel(&picture, 435, 180);
    assert!(r > 200 && g > 200 && b > 200, "the right was {r} {g} {b}");
}

/// How far off the wall seen through hot air stands, in metres: beyond it nothing is drawn.
const WALL_OFF_M: f64 = 300.0;

/// A wall of narrow upright stripes far off, the ground's height at the
/// camera's, and the air over it.
struct Heat {
    render: Box<dyn RenderPort>,
    shimmer: Option<Shimmer>,
    built: bool,
}

impl FrameHandler for Heat {
    fn frame(&mut self, _elapsed_seconds: f64) -> FrameControl {
        if self.built {
            return FrameControl::Continue;
        }
        self.built = true;
        let render = &mut self.render;
        let mesh = render.create_mesh(square()).unwrap();
        let red = render
            .create_material(MaterialDesc {
                unlit: true,
                ..MaterialDesc::colored([1.0, 0.0, 0.0, 1.0])
            })
            .unwrap();
        for stripe in -30..=30 {
            let transform = Transform {
                translation: FAR_AWAY + DVec3::new(f64::from(stripe) * 10.0, 0.0, -WALL_OFF_M),
                rotation: Quat::IDENTITY,
                scale: Vec3::new(2.5, 150.0, 1.0),
            };
            render
                .spawn_instance(InstanceDesc::new(mesh, red, transform))
                .unwrap();
        }
        render.set_camera(CameraDesc {
            transform: Transform {
                translation: FAR_AWAY,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
            },
            ..CameraDesc::default()
        });
        render.set_environment(EnvironmentDesc {
            clear_color: [0.0, 0.0, 0.0],
            shimmer: self.shimmer,
            ..EnvironmentDesc::default()
        });
        FrameControl::Continue
    }
}

fn seen_through(shimmer: Option<Shimmer>) -> Picture {
    let mut config = WgpuHostConfig::new(2);
    config.width_px = 1280;
    config.height_px = 720;
    let (sender, receiver) = mpsc::channel();
    config.picture = Some(Box::new(move |picture| {
        sender.send(picture).map_err(|error| error.to_string())
    }));
    let (host, render) = wgpu_adapters(config);
    Box::new(host)
        .run(Box::new(Heat {
            render: Box::new(render),
            shimmer,
            built: false,
        }))
        .unwrap();
    receiver.recv().unwrap()
}

#[test]
fn hot_air_bends_what_is_seen_near_the_horizon_and_nothing_else() {
    let cool = seen_through(None);
    let hot = seen_through(Some(Shimmer {
        wavers: 1.0,
        mirrors: 0.0,
        up: Vec3::Y,
        seconds: 5.0,
        plumes: [Plume::NONE; MAX_PLUMES],
    }));
    let changed = |rows: std::ops::Range<u32>| {
        let all = rows.len() * 1280;
        let other = rows
            .flat_map(|y| (0..1280).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let (a, b) = (pixel(&cool, *x, *y), pixel(&hot, *x, *y));
                a[0].abs_diff(b[0]) > 30
            })
            .count();
        other as f64 / all as f64
    };
    let near_horizon = changed(345..375);
    assert!(near_horizon > 0.02, "only {near_horizon} of it moved");
    assert!(changed(0..250) == 0.0);
    assert!(changed(470..720) == 0.0);
}

#[test]
fn hot_air_over_a_fire_bends_what_is_behind_it_and_nothing_beside_it() {
    let cool = seen_through(None);
    // Twenty metres ahead and to the right, over the height of the camera.
    let foot = FAR_AWAY + DVec3::new(6.0, 1.0, -20.0);
    let mut air = Shimmer {
        wavers: 0.0,
        mirrors: 0.0,
        up: Vec3::Y,
        seconds: 5.0,
        plumes: [Plume::NONE; MAX_PLUMES],
    };
    air.plumes[0] = Plume {
        foot,
        top: foot + DVec3::new(0.0, 12.0, 0.0),
        wide_m: 1.5,
    };
    let hot = seen_through(Some(air));
    let changed = |columns: std::ops::Range<u32>, rows: std::ops::Range<u32>| {
        let all = columns.len() * rows.len();
        let other = rows
            .flat_map(|y| columns.clone().map(move |x| (x, y)))
            .filter(|(x, y)| pixel(&cool, *x, *y)[0].abs_diff(pixel(&hot, *x, *y)[0]) > 30)
            .count();
        other as f64 / all as f64
    };
    // Six metres aside at twenty is three tenths of the way ahead.
    let Projection::Perspective { fov_y_rad, .. } = CameraDesc::default().projection;
    let across = |share: f64| (640.0 + share / f64::from(fov_y_rad * 0.5).tan() * 360.0) as u32;
    let middle = across(0.3);
    let over = changed(middle - 40..middle + 40, 180..320);
    assert!(over > 0.01, "only {over} of it moved");
    assert_eq!(changed(0..across(-0.15), 0..720), 0.0);
    // Nothing is hot under the fire.
    assert_eq!(changed(0..1280, 420..720), 0.0);
}
