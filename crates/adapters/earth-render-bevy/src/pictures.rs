//! The pictures a player takes, kept as files.

use ow_port_render::RenderError;
use std::path::{Path, PathBuf};

/// The most pictures of one name.
const MOST_OF_A_NAME: u32 = 10_000;

/// Where a player's pictures go.
#[derive(Debug, Clone, Default)]
pub(crate) struct Album {
    /// The folder, or none if there is nowhere to keep them.
    pub(crate) folder: Option<PathBuf>,
    /// The files asked for so far: one takes a few frames to be written.
    asked: Vec<PathBuf>,
}

impl Album {
    pub(crate) fn new(folder: Option<PathBuf>) -> Self {
        Self {
            folder,
            asked: Vec::new(),
        }
    }

    /// The file for a picture called `name`: a new one, whatever is there.
    pub(crate) fn file_for(&mut self, name: &str) -> Result<PathBuf, RenderError> {
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
        if name.is_empty() || name.starts_with('.') || !name.chars().all(plain) {
            return Err(RenderError::InvalidData(format!(
                "{name:?} is not a name for a picture"
            )));
        }
        // In a browser a picture is downloaded, and the browser keeps it from
        // others of its name.
        if cfg!(target_arch = "wasm32") {
            return Ok(PathBuf::from(format!("{name}.png")));
        }
        let Some(folder) = &self.folder else {
            return Err(RenderError::Unsupported(
                "keeping pictures without a folder for them".to_owned(),
            ));
        };
        let free = |path: &PathBuf| !path.exists() && !self.asked.contains(path);
        let file = (1..=MOST_OF_A_NAME)
            .map(|number| folder.join(file_name(name, number)))
            .find(free)
            .ok_or_else(|| {
                RenderError::InvalidData(format!("there are too many pictures called {name}"))
            })?;
        self.asked.push(file.clone());
        Ok(file)
    }
}

fn file_name(name: &str, number: u32) -> String {
    if number == 1 {
        format!("{name}.png")
    } else {
        format!("{name}-{number}.png")
    }
}

/// How a player is told where a picture goes.
pub(crate) fn words(file: &Path) -> String {
    if cfg!(target_arch = "wasm32") {
        format!("your downloads as {}", file.display())
    } else {
        file.display().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_picture_takes_the_place_of_another() {
        let folder = std::env::temp_dir().join(format!("earth-album-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("pier.png"), b"a picture").unwrap();
        let mut album = Album::new(Some(folder.clone()));
        assert_eq!(album.file_for("pier").unwrap(), folder.join("pier-2.png"));
        assert_eq!(album.file_for("pier").unwrap(), folder.join("pier-3.png"));
        assert_eq!(album.file_for("beach").unwrap(), folder.join("beach.png"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_name_cannot_lead_out_of_the_folder() {
        let mut album = Album::new(Some(PathBuf::from("pictures")));
        for name in ["../up", "a/b", "", ".hidden", "C:\\x"] {
            assert!(matches!(
                album.file_for(name),
                Err(RenderError::InvalidData(_))
            ));
        }
        assert!(matches!(
            Album::new(None).file_for("pier"),
            Err(RenderError::Unsupported(_))
        ));
    }
}
