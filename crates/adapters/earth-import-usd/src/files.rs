//! The files of a scene, which the library asks for by name while it works. It
//! gets those that were brought before, and the others are noted down.

use openusd::ar::{
    Asset, ResolvedPath, Resolver, join_package_relative_path, split_package_relative_path_inner,
    split_package_relative_path_outer,
};
use openusd::usdz::{package_contains, package_entry};
use ow_port_import::SourceFiles;
use ow_port_models::ModelError;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Error, ErrorKind, Read, Result as IoResult, Seek, SeekFrom};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The most bytes that the files of a scene may take together.
const MOST_BYTES: usize = 1024 * 1024 * 1024;

#[derive(Default)]
struct Held {
    files: BTreeMap<String, Arc<[u8]>>,
    asked: BTreeSet<String>,
    lost: BTreeSet<String>,
    bytes: usize,
}

/// The files that were brought so far.
#[derive(Clone, Default)]
pub(crate) struct Folder(Arc<Mutex<Held>>);

/// A name without `.` and `..`, or nothing for one that leads out of the folder.
fn tidy(name: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in name.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

impl Folder {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Brings a file.
    pub(crate) fn fetch(&self, files: &dyn SourceFiles, name: &str) -> Result<(), ModelError> {
        let left = MOST_BYTES.saturating_sub(self.held().bytes);
        let bytes = files.whole(name, left)?;
        let mut held = self.held();
        held.bytes += bytes.len();
        held.files.insert(name.to_owned(), bytes.into());
        Ok(())
    }

    /// Brings what was asked for in vain, as far as it is there. Whether any of
    /// it was.
    pub(crate) fn fetch_asked(&self, files: &dyn SourceFiles) -> Result<bool, ModelError> {
        let asked = std::mem::take(&mut self.held().asked);
        let mut is_any = false;
        for name in asked {
            if files.size(&name).is_ok() {
                self.fetch(files, &name)?;
                is_any = true;
            } else {
                self.held().lost.insert(name);
            }
        }
        Ok(is_any)
    }

    /// What was asked for and is not there.
    pub(crate) fn lost(&self) -> Vec<String> {
        self.held().lost.iter().cloned().collect()
    }

    /// The bytes of a file by its name, or a note that it is wanted.
    pub(crate) fn bytes(&self, name: &str) -> Option<Arc<[u8]>> {
        let name = tidy(name)?;
        let mut held = self.held();
        let found = held.files.get(&name).cloned();
        if found.is_none() && !held.lost.contains(&name) {
            held.asked.insert(name);
        }
        found
    }
}

/// A file the library reads.
struct Opened(Cursor<Arc<[u8]>>);

impl Read for Opened {
    fn read(&mut self, into: &mut [u8]) -> IoResult<usize> {
        self.0.read(into)
    }
}

impl Seek for Opened {
    fn seek(&mut self, to: SeekFrom) -> IoResult<u64> {
        self.0.seek(to)
    }
}

impl Asset for Opened {
    fn size(&self) -> IoResult<u64> {
        Ok(self.0.get_ref().len() as u64)
    }
}

impl Resolver for Folder {
    fn create_identifier(&self, asset_path: &str, anchor: Option<&ResolvedPath>) -> String {
        let anchor = anchor.map(|it| it.to_string_lossy().into_owned());
        let anchor = anchor
            .as_deref()
            .map(|it| it.split('[').next().unwrap_or(it));
        let folder = anchor.and_then(|it| it.rsplit_once('/'));
        let joined = match folder {
            Some((folder, _)) => format!("{folder}/{asset_path}"),
            None => asset_path.to_owned(),
        };
        // A name that leads out of the folder names nothing that is there.
        tidy(&joined).unwrap_or_else(|| format!("outside:{asset_path}"))
    }

    fn resolve(&self, asset_path: &str) -> Option<ResolvedPath> {
        if let Some((package, inner)) = split_package_relative_path_outer(asset_path) {
            let package = self.resolve(&package)?;
            let package = package.to_string_lossy();
            return package_contains(self, &package, &inner)
                .then(|| ResolvedPath::new(join_package_relative_path(&package, &inner)));
        }
        if asset_path.contains(':') {
            return None;
        }
        self.bytes(asset_path)?;
        tidy(asset_path).map(ResolvedPath::new)
    }

    fn resolve_for_new_asset(&self, _asset_path: &str) -> Option<ResolvedPath> {
        None
    }

    fn open_asset(&self, resolved_path: &ResolvedPath) -> IoResult<Box<dyn Asset>> {
        let path = resolved_path.to_string_lossy();
        if let Some((package, inner)) = split_package_relative_path_inner(&path) {
            let bytes = package_entry(self, &package, &inner)?;
            return Ok(Box::new(Opened(Cursor::new(bytes.to_vec().into()))));
        }
        let bytes = self.bytes(&path);
        let bytes = bytes.ok_or_else(|| Error::new(ErrorKind::NotFound, "no such file"))?;
        Ok(Box::new(Opened(Cursor::new(bytes))))
    }

    fn modification_timestamp(
        &self,
        _asset_path: &str,
        _resolved_path: &ResolvedPath,
    ) -> Option<std::time::SystemTime> {
        None
    }

    fn identity(&self) -> String {
        "the folder of the scene".to_owned()
    }
}
