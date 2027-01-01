//! The mods that ship with the build, so that they can be asked for by name,
//! in a browser tab too, which reads no files. They are also the examples of
//! the guide in `docs/modding.md`.

use crate::Scripts;
use earth_codec_image::ImageCodec;
use earth_models_gltf::GltfModels;
use ow_geo::Geodetic;
use ow_mods::{Files, Mod};
use ow_port_audio::AudioPort;
use ow_runtime::earth::look_into_files;
use ow_runtime::play::{PlayConfig, PlayServer, look_over_mod};
use std::path::Path;
use std::sync::Arc;

/// The name of each mod that ships, with its text: the files of the `mods`
/// folder.
pub const SHIPPED: [(&str, &str); 5] = [
    (
        "skate-plaza",
        include_str!("../../../../mods/skate-plaza.mod"),
    ),
    (
        "quiet-streets",
        include_str!("../../../../mods/quiet-streets.mod"),
    ),
    ("surveyor", include_str!("../../../../mods/surveyor.mod")),
    (
        "street-organ",
        include_str!("../../../../mods/street-organ/street-organ.mod"),
    ),
    (
        "tin-robot",
        include_str!("../../../../mods/tin-robot/tin-robot.mod"),
    ),
];

/// The files that those bring: the name of the mod, that of the file, and what
/// is in it.
const SHIPPED_FILES: [(&str, &str, &[u8]); 5] = [
    (
        "street-organ",
        "organ.glb",
        include_bytes!("../../../../mods/street-organ/organ.glb"),
    ),
    (
        "street-organ",
        "poster.png",
        include_bytes!("../../../../mods/street-organ/poster.png"),
    ),
    (
        "street-organ",
        "waltz.ogg",
        include_bytes!("../../../../mods/street-organ/waltz.ogg"),
    ),
    (
        "street-organ",
        "bell.wav",
        include_bytes!("../../../../mods/street-organ/bell.wav"),
    ),
    (
        "tin-robot",
        "robot.vrm",
        include_bytes!("../../../../mods/tin-robot/robot.vrm"),
    ),
];

/// The mod that ships under a name, if there is one.
pub fn shipped_mod(name: &str) -> Option<Mod> {
    let (_, text) = SHIPPED.iter().find(|(shipped, _)| *shipped == name)?;
    let mut it = Mod::parse(text).ok()?;
    let files = SHIPPED_FILES.iter().filter(|(of, ..)| *of == name);
    it.bring(
        files
            .map(|(_, file, bytes)| ((*file).to_owned(), Arc::from(*bytes)))
            .collect(),
    )
    .ok()?;
    Some(it)
}

/// The mod that ships under a name, or the one in the file `read` reads, with
/// the files it says are beside it.
pub fn mod_named(
    named: &str,
    mut read: impl FnMut(&Path) -> std::io::Result<Vec<u8>>,
) -> Result<Mod, String> {
    if let Some(it) = shipped_mod(named) {
        return Ok(it);
    }
    let path = Path::new(named);
    let text = read(path).map_err(|error| {
        format!("{named} is neither a mod that ships nor a file that reads: {error}")
    })?;
    let text = String::from_utf8(text).map_err(|_| format!("{named} is not text"))?;
    let mut it = Mod::parse(&text).map_err(|error| format!("{named} does not read: {error}"))?;
    let mut files = Files::new();
    // Their names are no paths, so each is in the folder of the mod.
    for note in &it.things.files {
        let beside = path.with_file_name(&note.name);
        let bytes = read(&beside).map_err(|error| format!("{}: {error}", beside.display()))?;
        files.insert(note.name.clone(), bytes.into());
    }
    it.bring(files)
        .map_err(|error| format!("{named}: {error}"))?;
    Ok(it)
}

/// Every rule there is with its value, one `name value` to a line, as a mod or
/// a file of rules writes them.
pub fn every_rule() -> String {
    let start = Geodetic::new(0.0, 0.0, 0.0);
    PlayServer::new(PlayConfig::free_play(start, 0.0))
        .rules_in_force()
        .to_text()
}

/// Looks over a mod with the adapters of this build: a few lines on what it is
/// and holds, and one for each thing that is wrong with it. Its sounds are
/// opened only with `audio`, which a server has none of.
pub fn check_mod(it: &Mod, audio: Option<&mut dyn AudioPort>) -> (String, Vec<String>) {
    let seen = look_over_mod(it, &mut Scripts::new());
    let mut about = format!("{} {}: {}", it.id, it.version, it.title);
    if !it.by.is_empty() {
        about.push_str(&format!(", by {}", it.by));
    }
    if !it.about.is_empty() {
        about.push_str(&format!("\n{}", it.about));
    }
    about.push_str(&format!("\nIt holds {}.", seen.holds));
    for need in &it.needs {
        about.push_str(&format!("\nIt needs {} {} or later.", need.id, need.least));
    }
    let models = GltfModels::new(Arc::new(ImageCodec));
    let files = look_into_files(it, &models, &ImageCodec, audio);
    for line in files.about {
        about.push_str(&format!("\n{line}"));
    }
    let mut problems = seen.problems;
    problems.extend(files.problems);
    (about, problems)
}

/// What [`check_mod`] says of the mod that ships under a name or is in a file,
/// in words: what it holds, and then whether anything is wrong with it, which
/// is the error.
pub fn tell_of_mod(
    named: &str,
    read: impl FnMut(&Path) -> std::io::Result<Vec<u8>>,
    audio: Option<&mut dyn AudioPort>,
) -> (String, Result<(), String>) {
    let it = match mod_named(named, read) {
        Ok(it) => it,
        Err(problem) => return (String::new(), Err(problem)),
    };
    let (mut about, problems) = check_mod(&it, audio);
    if problems.is_empty() {
        about.push_str("\nNothing is wrong with it.");
        return (about, Ok(()));
    }
    let problems = problems.join(&format!("\n{named}: "));
    (about, Err(format!("{named}: {problems}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_runtime::play::check::check_mods;
    use ow_runtime::play::{HOST_FUNCTIONS, MOD_CALLED, MOD_FUNCTIONS};

    #[test]
    fn every_mod_that_ships_is_without_fault() {
        for (name, _) in SHIPPED {
            let it = shipped_mod(name).unwrap();
            assert_eq!(it.id, name);
            let (about, problems) = check_mod(&it, None);
            assert!(problems.is_empty(), "{about}\n{problems:?}");
        }
        assert!(shipped_mod("no-such-thing").is_none());
    }

    #[test]
    fn faults_are_told_before_a_mod_is_used() {
        let head = "mod a\ntitle A\nversion 1\nfor 1\n";
        let script = |text: &str| format!("{head}script\n{text}\nend script\n");
        for (text, fault) in [
            (script("fn tick( {"), "does not read"),
            (script("fn tik(seconds) { }"), "none of the functions"),
            (
                format!("{head}rules\ntrafic.density 1\nend rules\n"),
                "no rule trafic.density",
            ),
        ] {
            let (_, problems) = check_mod(&Mod::parse(&text).unwrap(), None);
            assert!(
                problems.len() == 1 && problems[0].contains(fault),
                "{problems:?}"
            );
        }
    }

    #[test]
    fn the_files_of_a_mod_are_those_beside_it() {
        let text = "mod a\ntitle A\nversion 1\nfor 1\nfile organ.glb\n\
                    model m\nmesh organ.glb 0 0 0 1\nend model\n";
        let organ = shipped_mod("street-organ").unwrap().files["organ.glb"].clone();
        let folder = |path: &Path| match path.to_str() {
            Some("there/a.mod") => Ok(text.as_bytes().to_vec()),
            Some("there/organ.glb") => Ok(organ.to_vec()),
            _ => Err(std::io::ErrorKind::NotFound.into()),
        };
        assert!(mod_named("there/a.mod", folder).unwrap().has_files());
        assert!(mod_named("elsewhere/a.mod", folder).is_err());
        // Nobody would bump into it, which is told.
        let (about, outcome) = tell_of_mod("there/a.mod", folder, None);
        assert!(about.contains("organ.glb: a model of "), "{about}");
        assert!(outcome.unwrap_err().contains("solid box "));
        // Its files are to lie beside it.
        let alone = |path: &Path| match path.extension().and_then(|it| it.to_str()) {
            Some("mod") => Ok(text.as_bytes().to_vec()),
            _ => Err(std::io::ErrorKind::NotFound.into()),
        };
        let problem = mod_named("there/a.mod", alone).unwrap_err();
        assert!(problem.contains("organ.glb"), "{problem}");
    }

    #[test]
    fn a_mod_works_and_a_rogue_one_is_stopped_on_both_engines() {
        let scripts = || -> Box<dyn ow_port_script::ScriptPort> { Box::new(Scripts::new()) };
        let report = check_mods(
            || Box::new(earth_physics_rapier::RapierPhysics::new()),
            scripts,
        )
        .unwrap();
        assert!(report.held_off_m.is_some() && report.compared > 0);
        check_mods(
            || Box::new(earth_physics_avian::AvianPhysics::new()),
            scripts,
        )
        .unwrap();
    }

    #[test]
    fn the_example_of_the_guide_is_a_mod_without_fault() {
        let guide = include_str!("../../../../docs/modding.md");
        // Every other part between fences is one; those of commands say so.
        let parts = guide.split("```").skip(1).step_by(2);
        let text: String = parts.filter(|part| part.starts_with('\n')).collect();
        let (about, problems) = check_mod(&Mod::parse(&text).unwrap(), None);
        assert!(
            about.contains("1 rules, 1 items, 1 models, 1 places"),
            "{about}"
        );
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn the_guide_names_every_function_of_a_script() {
        let guide = include_str!("../../../../docs/modding.md");
        for (signature, _) in HOST_FUNCTIONS.iter().chain(&MOD_FUNCTIONS) {
            // Those only a scenario may call are left out.
            if ["step()", "clock()", "fail(text)"].contains(signature) {
                continue;
            }
            assert!(
                guide.contains(&format!("`{signature}`")),
                "the guide does not name {signature}"
            );
        }
        for called in MOD_CALLED {
            assert!(guide.contains(&format!("fn {called}(")), "{called}");
        }
    }
}
