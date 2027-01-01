//! What is done with a mod that is there: showing what it has, making one file
//! of it, taking that apart, and raising its version.

use crate::read;
use earth_audio_kira::KiraAudio;
use earth_composition::mods::{mod_named, shipped_mod, tell_of_mod};
use ow_mods::{Bundle, Mod, Version};
use std::path::{Path, PathBuf};

/// Writes a file, and the folders it is in.
pub(crate) fn write(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let why = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    if let Some(folder) = file.parent().filter(|it| !it.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).map_err(|error| why(folder, error))?;
    }
    std::fs::write(file, bytes).map_err(|error| why(file, error))
}

/// The names of all a mod has.
fn names_of(it: &Mod) -> String {
    let mut lines = vec![format!("{} {}: {}", it.id, it.version, it.title)];
    let mut tell = |what: &str, names: Vec<String>| {
        if !names.is_empty() {
            lines.push(format!("{what}:"));
            lines.extend(names.into_iter().map(|name| format!("  {name}")));
        }
    };
    let things = &it.things;
    tell(
        "needs",
        (it.needs.iter())
            .map(|need| format!("{} {}", need.id, need.least))
            .collect(),
    );
    tell(
        "rule",
        it.rules
            .iter()
            .map(|(name, value)| format!("{name} {value}"))
            .collect(),
    );
    tell(
        "item",
        it.items
            .items()
            .map(|item| format!("{} ({})", item.id, item.name))
            .collect(),
    );
    tell("model", things.models.keys().cloned().collect());
    tell(
        "place",
        (things.places.iter())
            .map(|place| {
                let (latitude, longitude) = place.at_deg;
                let what = format!("{}: {} at {latitude} {longitude}", place.name, place.word);
                match &place.offer {
                    Some(offer) => format!("{what}, press E to {}", offer.words),
                    None => what,
                }
            })
            .collect(),
    );
    tell(
        "person",
        things.people.iter().map(|it| it.name.clone()).collect(),
    );
    tell(
        "character",
        things.characters.iter().map(|it| it.name.clone()).collect(),
    );
    tell(
        "file",
        things.files.iter().map(|it| it.name.clone()).collect(),
    );
    tell(
        "event",
        (it.events.iter())
            .map(|event| format!("{} ({})", event.name, event.title))
            .collect(),
    );
    tell(
        "panel",
        (it.panels.iter())
            .map(|panel| format!("{} ({})", panel.name, panel.title))
            .collect(),
    );
    lines.join("\n")
}

/// Tells the names of all a mod has.
pub(crate) fn show(named: &str) -> Result<String, String> {
    Ok(names_of(&mod_named(named, read)?))
}

/// Makes one file of a mod and what it brings, if nothing is wrong with it.
pub(crate) fn bundle(named: &str, out: Option<&str>) -> Result<String, String> {
    let mut audio = KiraAudio::new();
    let (_, outcome) = tell_of_mod(named, read, Some(&mut audio));
    outcome?;
    let it = mod_named(named, read)?;
    let file = out.map_or_else(|| PathBuf::from(format!("{}.zip", it.id)), PathBuf::from);
    let bytes = Bundle::write(&it);
    write(&file, &bytes)?;
    let mut told = format!(
        "{} holds {} {} in {} KiB. Whoever gets it plays with --mod {}",
        file.display(),
        it.id,
        it.version,
        bytes.len().div_ceil(1024),
        file.display()
    );
    for need in it
        .needs
        .iter()
        .filter(|need| shipped_mod(&need.id).is_none())
    {
        told.push_str(&format!(
            "\nIt needs {} {}, which is not in it: pass that on too, to lie beside it.",
            need.id, need.least
        ));
    }
    Ok(told)
}

/// Takes a bundle apart into a folder of the mod's name in `folder`.
pub(crate) fn unpack(file: &str, folder: &Path) -> Result<String, String> {
    let bytes = read(Path::new(file)).map_err(|error| format!("{file}: {error}"))?;
    let it = Bundle::read(&bytes).map_err(|error| format!("{file}: {error}"))?;
    let folder = folder.join(&it.id);
    if folder.exists() {
        return Err(format!("{} is there already", folder.display()));
    }
    write(&folder.join(format!("{}.mod", it.id)), it.text.as_bytes())?;
    // The names of a mod's files are no paths.
    for (name, bytes) in &it.files {
        write(&folder.join(name), bytes)?;
    }
    Ok(format!("{} is in {}.", it.title, folder.display()))
}

/// A version after one: the next large, middle or small one, or a number.
fn after(version: Version, step: &str) -> Result<Version, String> {
    let Version(major, minor, patch) = version;
    let next = match step {
        "major" => major.checked_add(1).map(|major| Version(major, 0, 0)),
        "minor" => minor.checked_add(1).map(|minor| Version(major, minor, 0)),
        "patch" => patch
            .checked_add(1)
            .map(|patch| Version(major, minor, patch)),
        number => Version::parse(number),
    };
    next.ok_or_else(|| {
        format!(
            "a version goes up by major, minor or patch, or is a number such as 1.2.0, not {step:?}"
        )
    })
}

/// The text of a mod with another version, and nothing else changed.
fn with_version(text: &str, version: Version) -> String {
    let mut is_done = false;
    let lines = text.split_inclusive('\n').map(|line| {
        if is_done || line.split_whitespace().next() != Some("version") {
            return line.to_owned();
        }
        is_done = true;
        let end = &line[line.trim_end().len()..];
        format!("version {version}{end}")
    });
    lines.collect()
}

/// Raises the version of a mod in its file.
pub(crate) fn raise(named: &str, step: &str) -> Result<String, String> {
    let mut file = PathBuf::from(named);
    if file.is_dir()
        && let Some(name) = file.file_name().and_then(|name| name.to_str())
    {
        file = file.join(format!("{name}.mod"));
    }
    let text =
        std::fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    let it = Mod::parse(&text).map_err(|error| format!("{}: {error}", file.display()))?;
    let next = after(it.version, step)?;
    write(&file, with_version(&text, next).as_bytes())?;
    Ok(format!("{} was {} and is {next}.", it.id, it.version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_raised_and_nothing_else() {
        let text = "mod a\r\ntitle A\r\n version 1.2 \r\nfor 1\r\nmodel version\r\n";
        let version = Mod::parse("mod a\ntitle A\nversion 1.2\nfor 1")
            .unwrap()
            .version;
        for (step, next) in [
            ("major", "2.0.0"),
            ("minor", "1.3.0"),
            ("patch", "1.2.1"),
            ("7", "7.0.0"),
        ] {
            let text = with_version(text, after(version, step).unwrap());
            assert_eq!(
                text,
                format!("mod a\r\ntitle A\r\nversion {next} \r\nfor 1\r\nmodel version\r\n")
            );
        }
        assert!(after(version, "huge").is_err());
        assert!(after(Version(1, u16::MAX, 0), "minor").is_err());
    }

    #[test]
    fn all_a_mod_has_is_named() {
        let text = names_of(&shipped_mod("skate-plaza").unwrap());
        for line in [
            "skate-plaza 1.0.0: Skate plaza",
            "model:\n  plaza\n  rail\n  stand",
            "press E to borrow a board",
        ] {
            assert!(text.contains(line), "{line} is not in\n{text}");
        }
    }

    #[test]
    fn a_mod_is_bundled_and_unpacked_again() {
        let folder = std::env::temp_dir().join(format!("earth-mod-{}", std::process::id()));
        let zip = folder.join("organ.zip");
        bundle("street-organ", zip.to_str()).unwrap();
        unpack(zip.to_str().unwrap(), &folder).unwrap();
        let again = mod_named(folder.join("street-organ").to_str().unwrap(), read).unwrap();
        assert_eq!(again, shipped_mod("street-organ").unwrap());
        // What is there is not written over.
        assert!(unpack(zip.to_str().unwrap(), &folder).is_err());
        // One with something wrong is not passed on.
        let bad = folder.join("bad.mod");
        write(&bad, b"mod bad\ntitle A\nversion 1\nfor 1\nneeds nobody\n").unwrap();
        let problem = bundle(bad.to_str().unwrap(), zip.to_str()).unwrap_err();
        assert!(problem.contains("nobody"), "{problem}");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
