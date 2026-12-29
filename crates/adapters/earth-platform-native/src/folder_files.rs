//! Files that players pass on to each other, in a folder of their own.

use ow_port_platform::{
    FileError, FilePort, MAX_TAKEN, MAX_TAKEN_BYTES, TakenFile, is_plain_file_name,
};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

/// A folder that what is given is put into, and that what others gave is put
/// into by the player. Asking takes every file in it that fits.
#[derive(Debug)]
pub struct FolderFiles {
    folder: PathBuf,
    coming: Vec<TakenFile>,
}

impl FolderFiles {
    /// Files in `folder`, which is made once something is to go into it.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            coming: Vec::new(),
        }
    }

    /// The folder in full, as far as the system tells.
    fn place(&self) -> String {
        std::path::absolute(&self.folder)
            .unwrap_or_else(|_| self.folder.clone())
            .display()
            .to_string()
    }

    /// The names of the files whose names end so, in order.
    fn names(&self, ending: &str) -> std::io::Result<Vec<String>> {
        let entries = match std::fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| name.ends_with(ending))
            .collect();
        names.sort_unstable();
        names.truncate(MAX_TAKEN);
        Ok(names)
    }
}

/// What is in a file, unless it is none, cannot be read or is too long.
fn contents(path: &Path) -> Option<Vec<u8>> {
    // A pipe or a device would never end.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    let most = MAX_TAKEN_BYTES as u64 + 1;
    File::open(path)
        .ok()?
        .take(most)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= MAX_TAKEN_BYTES).then_some(bytes)
}

impl FilePort for FolderFiles {
    fn give(&mut self, name: &str, bytes: &[u8]) -> Result<String, FileError> {
        if !is_plain_file_name(name) {
            return Err(FileError::BadName(name.to_owned()));
        }
        // Written beside it and moved into its place, so that an earlier one stays whole
        // until then.
        let partial = self.folder.join(format!("{name}.partial"));
        std::fs::create_dir_all(&self.folder)
            .and_then(|()| std::fs::write(&partial, bytes))
            .and_then(|()| std::fs::rename(&partial, self.folder.join(name)))
            .map_err(|error| FileError::Refused(format!("{}: {error}", self.place())))?;
        Ok(self.place())
    }

    fn ask(&mut self, ending: &str) -> Result<String, FileError> {
        let refused = |error: std::io::Error| {
            FileError::Refused(format!("{}: {error}", self.folder.display()))
        };
        let names = self.names(ending).map_err(refused)?;
        if names.is_empty() {
            // The folder is there for them to find.
            std::fs::create_dir_all(&self.folder).map_err(refused)?;
            return Ok(format!(
                "Put the files in {} and choose this again",
                self.place()
            ));
        }
        self.coming.extend(names.into_iter().filter_map(|name| {
            let bytes = contents(&self.folder.join(&name))?;
            Some(TakenFile { name, bytes })
        }));
        if self.coming.is_empty() {
            return Err(FileError::Refused(format!(
                "None of the files in {} can be read",
                self.place()
            )));
        }
        Ok(String::new())
    }

    fn poll(&mut self) -> Vec<TakenFile> {
        std::mem::take(&mut self.coming)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_has_no_files_is_told_where_to_put_them() {
        let folder =
            std::env::temp_dir().join(format!("earth-folder-files-{}", std::process::id()));
        let mut files = FolderFiles::new(&folder);
        let told = files.ask(".scenario").unwrap();
        assert!(told.contains("earth-folder-files-"), "{told}");
        assert!(folder.is_dir() && files.poll().is_empty());

        // Too long, a folder, and not of the kind that was asked for.
        std::fs::write(folder.join("a.scenario"), vec![0; MAX_TAKEN_BYTES + 1]).unwrap();
        std::fs::create_dir_all(folder.join("b.scenario")).unwrap();
        std::fs::write(folder.join("c.txt"), "c").unwrap();
        assert!(files.ask(".scenario").is_err());
        std::fs::write(folder.join("from a friend.scenario"), "d").unwrap();
        assert_eq!(files.ask(".scenario"), Ok(String::new()));
        let came = files.poll();
        assert_eq!(came.len(), 1);
        assert_eq!(came[0].name, "from a friend.scenario");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
