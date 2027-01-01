//! The host port: Bevy's application and frame loop.

use crate::apply::{Mirror, apply_commands};
use crate::boxes::BoxesPlugin;
use crate::capture::{CaptureState, capture_frame};
use crate::config::BevyHostConfig;

use crate::grain::GrainPlugin;
use crate::input::collect_input;
use crate::lettering::LetteringPlugin;
use crate::nearer::NearerPlugin;
use crate::pictures::Album;
use crate::platform_port::BevyPlatform;
use crate::relief::ReliefPlugin;
use crate::render_port::BevyRender;
use crate::rumble::shake_gamepads;
use crate::shared::SharedHandle;
use crate::sharpness::{Sharpness, sharpen};
use crate::shimmer::ShimmerPlugin;
use crate::sky::SkyPlugin;
use crate::smoothing::SmoothingPlugin;
use crate::ui_port::{BevyUi, UiPool, apply_ui};
use crate::unnamed::UnnamedPlugin;
use crate::water::WaterPlugin;
use crate::wind::WindPlugin;
use bevy::app::{AppExit, PanicHandlerPlugin};
use bevy::pbr::decal::clustered::clustered_decals_are_usable;
use bevy::prelude::*;
use bevy::render::error_handler::{RenderError, RenderErrorHandler, RenderErrorPolicy};
use bevy::render::renderer::{RenderAdapter, RenderAdapterInfo, RenderDevice};
use bevy::render::settings::WgpuFeatures;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowResolution};
use ow_port_platform::{FrameControl, FrameHandler, HostPort, PlatformError, Viewport};
use ow_port_render::{BlockFormat, RenderCapabilities};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// The shared state, as a Bevy resource.
#[derive(Resource)]
pub(crate) struct SharedResource(pub(crate) SharedHandle);

/// The application's frame handler, as a Bevy resource.
#[derive(Resource)]
struct Handler(Mutex<Box<dyn FrameHandler>>);

/// A fixed frame length to report instead of real time, when one is set.
#[derive(Resource)]
struct FixedFrame(Option<f64>);

/// The host port backed by Bevy: it opens the window and runs the frame loop.
pub struct BevyHost {
    config: BevyHostConfig,
    shared: SharedHandle,
    stopped: Option<WhenDrawingStops>,
}

/// What is done when the graphics device is lost or refuses what it is given.
type WhenDrawingStops = Box<dyn Fn(&str) + Send + Sync>;

/// The same, as a Bevy resource, until it is done.
#[derive(Resource)]
struct DrawingStops(Option<WhenDrawingStops>);

impl BevyHost {
    /// Has `act` done, with the reason in words for a log, when the graphics device is
    /// lost or refuses what it is given. The application ends then, which in a browser
    /// leaves the last picture standing with nothing to say why.
    pub fn when_drawing_stops(&mut self, act: WhenDrawingStops) {
        self.stopped = Some(act);
    }
}

/// Ends the application at the first fault in drawing: going on would flash, and what
/// was on a device that is lost is gone.
fn stop_drawing(
    error: &RenderError,
    main_world: &mut World,
    _render_world: &mut World,
) -> RenderErrorPolicy {
    let act = main_world
        .get_resource_mut::<DrawingStops>()
        .and_then(|mut stops| stops.0.take());
    if let Some(act) = act {
        act(&format!("{:?}: {}", error.ty, error.description));
        main_world.write_message(AppExit::error());
    }
    RenderErrorPolicy::StopRendering
}

/// Creates the three Bevy-backed adapters, which share one window and scene.
pub fn bevy_adapters(config: BevyHostConfig) -> (BevyHost, BevyRender, BevyPlatform, BevyUi) {
    let viewport = Viewport {
        width_px: config.width_px,
        height_px: config.height_px,
        scale_factor: 1.0,
    };
    let shared = SharedHandle::new(config.platform.clone(), viewport);
    shared.lock().album = Album::new(config.pictures.clone());
    let render = BevyRender {
        shared: shared.clone(),
    };
    let platform = BevyPlatform {
        shared: shared.clone(),
        clipboard: None,
    };
    let ui = BevyUi {
        shared: shared.clone(),
    };
    let host = BevyHost {
        config,
        shared,
        stopped: None,
    };
    (host, render, platform, ui)
}

/// Reads what the graphics device can do, once the renderer has started.
fn probe_renderer(
    shared: Res<SharedResource>,
    info: Res<RenderAdapterInfo>,
    device: Res<RenderDevice>,
    adapter: Res<RenderAdapter>,
) {
    let features = device.features();
    let limits = device.limits();
    // Compared by name so that this crate need not name the graphics library
    // underneath Bevy.
    let low_power = format!("{:?}", info.device_type) != "DiscreteGpu";
    shared.0.lock().render_capabilities = RenderCapabilities {
        adapter_name: format!("bevy on {:?}: {}", info.backend, info.name),
        draws_pixels: true,
        ray_tracing: features.contains(WgpuFeatures::EXPERIMENTAL_RAY_QUERY),
        mesh_shaders: features.contains(WgpuFeatures::EXPERIMENTAL_MESH_SHADER),
        compute_shaders: limits.max_compute_workgroups_per_dimension > 0,
        bones: true,
        light_masks: clustered_decals_are_usable(&device, &adapter),
        block_pictures: if features.contains(WgpuFeatures::TEXTURE_COMPRESSION_BC) {
            Some(BlockFormat::Bc1)
        } else if features.contains(WgpuFeatures::TEXTURE_COMPRESSION_ETC2) {
            Some(BlockFormat::Etc2)
        } else {
            None
        },
        max_texture_size: limits.max_texture_dimension_2d,
        graphics_memory_bytes: None,
        low_power_device: low_power,
    };
}

/// Publishes the window's size and applies pointer capture requests.
fn sync_window(
    shared: Res<SharedResource>,
    window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
) {
    let (window, mut cursor) = window.into_inner();
    let mut shared = shared.0.lock();
    shared.viewport = Viewport {
        width_px: window.physical_width().max(1),
        height_px: window.physical_height().max(1),
        scale_factor: window.scale_factor(),
    };
    if let Some(captured) = shared.pointer_capture.take() {
        cursor.grab_mode = if captured {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
        cursor.visible = !captured;
    }
}

/// Runs the application's frame handler once.
fn run_frame(
    handler: Res<Handler>,
    shared: Res<SharedResource>,
    fixed: Res<FixedFrame>,
    capture: Res<CaptureState>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    if capture.is_taken() {
        return;
    }
    let elapsed = fixed.0.unwrap_or_else(|| time.delta_secs_f64());
    // The shared state must not be locked here: the handler calls back into
    // the ports, which lock it themselves.
    let control = handler
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .frame(elapsed);
    if control == FrameControl::Exit || shared.0.lock().exit_requested {
        exit.write(AppExit::Success);
    }
}

impl HostPort for BevyHost {
    fn run(self: Box<Self>, handler: Box<dyn FrameHandler>) -> Result<(), PlatformError> {
        let Self {
            config,
            shared,
            stopped,
        } = *self;
        let stopped = stopped.unwrap_or_else(|| Box::new(|_| {}));
        let window = Window {
            title: config.title.clone(),
            resolution: WindowResolution::new(config.width_px, config.height_px),
            canvas: config.canvas_selector.clone(),
            fit_canvas_to_parent: config.canvas_selector.is_some(),
            prevent_default_event_handling: true,
            ..Window::default()
        };
        let mut plugins = DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..WindowPlugin::default()
        });
        if config.canvas_selector.is_some() {
            // It would take the place of what the page does when the program panics.
            plugins = plugins.disable::<PanicHandlerPlugin>();
        }
        let mut app = App::new();
        if config.canvas_selector.is_some() {
            app.add_plugins(UnnamedPlugin);
        }
        app.add_plugins(plugins)
            .add_plugins(LetteringPlugin)
            .add_plugins(BoxesPlugin)
            // Before the others, whose materials ask for its shader as soon as they are added.
            .add_plugins(NearerPlugin)
            .add_plugins(WaterPlugin)
            .add_plugins(SmoothingPlugin)
            .add_plugins(GrainPlugin)
            .add_plugins(WindPlugin)
            .add_plugins(ReliefPlugin)
            .add_plugins(SkyPlugin)
            .add_plugins(ShimmerPlugin)
            .insert_resource(SharedResource(shared))
            .insert_resource(Handler(Mutex::new(handler)))
            .insert_resource(DrawingStops(Some(stopped)))
            .insert_resource(RenderErrorHandler(stop_drawing))
            .insert_resource(FixedFrame(config.fixed_frame_seconds))
            .insert_resource(CaptureState::new(config.capture))
            .init_resource::<Mirror>()
            .init_resource::<UiPool>()
            .init_resource::<Sharpness>()
            .add_systems(Startup, probe_renderer)
            .add_systems(
                Update,
                (
                    collect_input,
                    sync_window,
                    run_frame,
                    shake_gamepads,
                    (apply_commands, ApplyDeferred, sharpen).chain(),
                    apply_ui,
                    capture_frame,
                )
                    .chain(),
            );
        if let Some(seconds) = config.fixed_frame_seconds {
            // What moves by itself keeps time with the frames too.
            let frame = Duration::try_from_secs_f64(seconds).unwrap_or_default();
            app.insert_resource(TimeUpdateStrategy::ManualDuration(frame));
        }
        match app.run() {
            AppExit::Success => Ok(()),
            AppExit::Error(code) => Err(PlatformError::StartupFailed(format!(
                "the Bevy application exited with code {code}"
            ))),
        }
    }
}
