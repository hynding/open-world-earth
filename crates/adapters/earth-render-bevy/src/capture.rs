//! Saving one frame to a file, for automated checks.

use crate::config::Capture;
use crate::host::SharedResource;
use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use earth_codec_image::{RgbImage, encode_jpeg};
use ow_port_render::{CopiedPicture, PictureRequest};
use std::path::{Path, PathBuf};

/// How many frames to keep running after asking for the screenshot, so the
/// renderer has time to read the frame back and write the file.
const FRAMES_TO_WAIT_AFTER_CAPTURE: u32 = 30;

/// How good the pictures copied for the core are, 1 to 100.
const JPEG_QUALITY: u8 = 88;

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

    /// Whether the picture has been asked for. The session stands still from then on, so
    /// that what it did last is what the picture shows, however long saving it takes.
    pub(crate) fn is_taken(&self) -> bool {
        self.request
            .as_ref()
            .is_some_and(|request| self.frame >= request.after_frames)
    }
}

/// What the frame being drawn is wanted for.
pub(crate) enum Wanted {
    /// A file for the player.
    File(PathBuf),
    /// The core, by the number of its request, with at most so many pixels along the longer
    /// side.
    Copy(u64, u32),
}

/// Has the frame being drawn read back once, for everything it is wanted for: Bevy takes one
/// picture of a window in a frame, and no second.
pub(crate) fn keep_frame(commands: &mut Commands, wanted: Vec<Wanted>) {
    let mut wanted = wanted.into_iter().filter(|wanted| match wanted {
        Wanted::File(file) => has_folder(file),
        Wanted::Copy(..) => true,
    });
    let Some(first) = wanted.next() else {
        return;
    };
    let mut frame = commands.spawn(Screenshot::primary_window());
    for wanted in std::iter::once(first).chain(wanted) {
        match wanted {
            Wanted::File(file) => {
                frame.observe(save_to_disk(file));
            }
            Wanted::Copy(number, most_px) => {
                frame.observe(
                    move |captured: On<ScreenshotCaptured>, shared: Res<SharedResource>| match copy(
                        &captured.image,
                        number,
                        most_px,
                    ) {
                        Ok(picture) => shared.0.lock().copied.push(picture),
                        Err(why) => warn!("a frame could not be copied: {why}"),
                    },
                );
            }
        }
    }
}

/// The frame as the bytes of a JPEG file, made smaller if it has to be.
fn copy(frame: &Image, number: u64, most_px: u32) -> Result<CopiedPicture, String> {
    let mut seen = frame
        .clone()
        .try_into_dynamic()
        .map_err(|why| why.to_string())?;
    if seen.width().max(seen.height()) > most_px {
        seen = seen.thumbnail(most_px, most_px);
    }
    let seen = seen.to_rgb8();
    let (width_px, height_px) = seen.dimensions();
    let picture = RgbImage {
        width: width_px,
        height: height_px,
        pixels: seen.into_raw(),
    };
    Ok(CopiedPicture {
        request: PictureRequest(number),
        width_px,
        height_px,
        jpeg: encode_jpeg(&picture, JPEG_QUALITY).map_err(|why| why.to_string())?,
    })
}

/// Makes the folder for a picture. Returns whether there is one.
fn has_folder(file: &Path) -> bool {
    let folder = file
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty());
    if let Some(folder) = folder
        && let Err(error) = std::fs::create_dir_all(folder)
    {
        warn!("no folder for pictures at {}: {error}", folder.display());
        return false;
    }
    true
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_goes_on_up_to_the_frame_of_its_picture() {
        let mut state = CaptureState::new(Some(Capture {
            path: "a.png".into(),
            after_frames: 3,
        }));
        for (frame, is_taken) in [(0, false), (2, false), (3, true), (4, true)] {
            state.frame = frame;
            assert_eq!(state.is_taken(), is_taken, "after {frame} frames");
        }
        assert!(!CaptureState::new(None).is_taken());
    }
}
