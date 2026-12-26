//! Saving one frame to a file, for automated checks.

use crate::config::Capture;
use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::path::PathBuf;

/// How many frames to keep running after asking for the screenshot, so the
/// renderer has time to read the frame back and write the file.
const FRAMES_TO_WAIT_AFTER_CAPTURE: u32 = 30;

/// Progress towards a requested capture.
#[derive(Resource)]
pub(crate) struct CaptureState {
    request: Option<Capture>,
    frame: u32,
}

impl CaptureState {
    pub(crate) fn new(request: Option<Capture>) -> Self {
        Self { request, frame: 0 }
    }
}

/// Saves the frame being drawn as a picture, making the folder for it.
pub(crate) fn save_picture(commands: &mut Commands, file: PathBuf) {
    let folder = file
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty());
    if let Some(folder) = folder
        && let Err(error) = std::fs::create_dir_all(folder)
    {
        warn!("no folder for pictures at {}: {error}", folder.display());
        return;
    }
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(file));
}

/// Asks for the screenshot on the requested frame, then closes the
/// application once it has had time to be written.
pub(crate) fn capture_frame(
    mut state: ResMut<CaptureState>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(request) = state.request.clone() else {
        return;
    };
    state.frame += 1;
    if state.frame == request.after_frames {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(request.path));
    } else if state.frame >= request.after_frames + FRAMES_TO_WAIT_AFTER_CAPTURE {
        exit.write(AppExit::Success);
    }
}
