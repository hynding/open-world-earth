//! The mods that ship with the build, so that they can be asked for by name,
//! in a browser tab too, which reads no files. They are also the examples of
//! the guide in `docs/modding.md`.

use crate::Scripts;
use earth_codec_image::ImageCodec;
use earth_models_gltf::GltfModels;
use ow_geo::Geodetic;
use ow_mods::{Bundle, Files, MOST_MODS, Mod, arrange, conflicts};
use ow_port_audio::AudioPort;
use ow_rules::RuleSet;
use ow_runtime::earth::look_into_files;
use ow_runtime::play::{PlayConfig, PlayServer, look_over_mod};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The name of each mod that ships, with its text: the files of the `mods`
/// folder.
pub const SHIPPED: [(&str, &str); 6] = [
    (
        "skate-plaza",
        include_str!("../../../../mods/skate-plaza.mod"),
    ),
    (
        "plaza-contest",
        include_str!("../../../../mods/plaza-contest.mod"),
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

/// The mod that ships under a name, or the one that `read` reads: a mod file
/// with the files it says are beside it, a bundle, or a folder that holds a mod
/// file of its own name.
pub fn mod_named(
    named: &str,
    mut read: impl FnMut(&Path) -> std::io::Result<Vec<u8>>,
) -> Result<Mod, String> {
    if let Some(it) = shipped_mod(named) {
        return Ok(it);
    }
    let path = Path::new(named);
    let (path, bytes) = match read(path) {
        Ok(bytes) => (path.to_owned(), bytes),
        Err(error) => in_folder(path)
            .and_then(|inside| Some((inside.clone(), read(&inside).ok()?)))
            .ok_or_else(|| {
                format!("{named} is neither a mod that ships nor a file that reads: {error}")
            })?,
    };
    if Bundle::is_one(&bytes) {
        return Bundle::read(&bytes).map_err(|error| format!("{named}: {error}"));
    }
    let text = String::from_utf8(bytes).map_err(|_| format!("{named} is not text"))?;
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

/// The mod file of a folder's own name in it.
fn in_folder(folder: &Path) -> Option<PathBuf> {
    let mut name = folder.file_name()?.to_owned();
    name.push(".mod");
    Some(folder.join(name))
}

/// The mods that `it` needs and that are not among `have`, with those that they
/// need: the ones that ship, and else what lies beside the file or folder
/// `named` that it is from. One that is not found is left out.
pub fn needed_by(
    it: &Mod,
    named: &str,
    have: &[Mod],
    mut read: impl FnMut(&Path) -> std::io::Result<Vec<u8>>,
) -> Vec<Mod> {
    let mut found: Vec<Mod> = Vec::new();
    let needs = |it: &Mod| -> Vec<String> { it.needs.iter().map(|need| need.id.clone()).collect() };
    let mut wanted = needs(it);
    while let Some(id) = wanted.pop() {
        let mut here = have.iter().chain(&found);
        if id == it.id || here.any(|other| other.id == id) || found.len() >= MOST_MODS {
            continue;
        }
        let other = shipped_mod(&id).or_else(|| {
            // A name of a mod is no path. Beside a mod in a folder of its own is
            // what is beside that folder.
            let folders = Path::new(named).ancestors().skip(1).take(2);
            let places = folders.flat_map(|folder| {
                let forms = [format!("{id}.mod"), id.clone(), format!("{id}.zip")];
                forms.map(|form| folder.join(form))
            });
            places
                .filter_map(|place| mod_named(place.to_str()?, &mut read).ok())
                .find(|other| other.id == id)
        });
        if let Some(other) = other {
            wanted.extend(needs(&other));
            found.push(other);
        }
    }
    found
}

/// Every rule there is with its value.
pub fn rules_in_force() -> RuleSet {
    let start = Geodetic::new(0.0, 0.0, 0.0);
    PlayServer::new(PlayConfig::free_play(start, 0.0)).rules_in_force()
}

/// The same with one `name value` to a line, as a mod or a file of rules
/// writes them.
pub fn every_rule() -> String {
    rules_in_force().to_text()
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
    tell_of_mods(&[named.to_owned()], read, audio)
}

/// The same of several that are to be used together. What they need is brought
/// where it is found, and each is tried with the others: what cannot be used is
/// wrong, and what several of them set is told.
pub fn tell_of_mods(
    named: &[String],
    mut read: impl FnMut(&Path) -> std::io::Result<Vec<u8>>,
    mut audio: Option<&mut dyn AudioPort>,
) -> (String, Result<(), String>) {
    let mut told: Vec<String> = Vec::new();
    let mut wrong: Vec<String> = Vec::new();
    let mut given: Vec<(&str, Mod)> = Vec::new();
    for name in named {
        match mod_named(name, &mut read) {
            Ok(it) => given.push((name, it)),
            Err(problem) => wrong.push(problem),
        }
    }
    let mut all: Vec<Mod> = given.iter().map(|(_, it)| it.clone()).collect();
    for (name, it) in &given {
        let audio: Option<&mut dyn AudioPort> = match &mut audio {
            Some(audio) => Some(&mut **audio),
            None => None,
        };
        let (about, problems) = check_mod(it, audio);
        told.push(about);
        wrong.extend(problems.iter().map(|problem| format!("{name}: {problem}")));
        let brought = needed_by(it, name, &all, &mut read);
        for other in &brought {
            told.push(format!("{} {} comes with it.", other.id, other.version));
        }
        all.extend(brought);
    }
    let (laid, left_out) = arrange(all);
    wrong.extend(left_out);
    if laid.len() > 1 {
        let order: Vec<&str> = laid.iter().map(|it| it.id.as_str()).collect();
        told.push(format!(
            "They are laid down in this order: {}.",
            order.join(", ")
        ));
    }
    told.extend(conflicts(&laid));
    if wrong.is_empty() {
        let them = if given.len() > 1 { "them" } else { "it" };
        told.push(format!("Nothing is wrong with {them}."));
        return (told.join("\n"), Ok(()));
    }
    (told.join("\n"), Err(wrong.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PhysicsChoice;
    use ow_runtime::play::check::check_mods;
    use ow_runtime::play::{HAPPENINGS, HOST_FUNCTIONS, MOD_CALLED, MOD_FUNCTIONS, OF_SCENARIOS};

    #[test]
    fn every_mod_that_ships_is_without_fault() {
        for (name, _) in SHIPPED {
            let it = shipped_mod(name).unwrap();
            assert_eq!(it.id, name);
            let (about, problems) = check_mod(&it, None);
            assert!(problems.is_empty(), "{about}\n{problems:?}");
            let none = |_: &Path| Err(std::io::ErrorKind::NotFound.into());
            let (about, outcome) = tell_of_mod(name, none, None);
            assert_eq!(outcome, Ok(()), "{about}");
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

    /// A folder with a mod of its own name, a bundle beside it, and what each needs.
    #[test]
    fn what_a_mod_needs_is_found_beside_it() {
        let text = |id: &str, more: &str| format!("mod {id}\ntitle A\nversion 1\nfor 1\n{more}");
        let bundled = Mod::parse(&text("b", "needs c 2\nneeds skate-plaza")).unwrap();
        let bundle = Bundle::write(&bundled);
        let mut c = text("c", "").replace("version 1", "version 2");
        let read = |path: &Path| match path.to_str() {
            Some("mods/a/a.mod") => Ok(text("a", "needs b").into_bytes()),
            Some("mods/b.zip") => Ok(bundle.clone()),
            Some("mods/c.mod") => Ok(c.clone().into_bytes()),
            _ => Err(std::io::ErrorKind::NotFound.into()),
        };
        for named in ["mods/a", "mods/a/a.mod"] {
            let it = mod_named(named, read).unwrap();
            let found = needed_by(&it, named, &[], read);
            let mut ids: Vec<&str> = found.iter().map(|it| it.id.as_str()).collect();
            ids.sort_unstable();
            assert_eq!(ids, ["b", "c", "skate-plaza"]);
            let (about, outcome) = tell_of_mod(named, read, None);
            assert_eq!(outcome, Ok(()));
            assert!(about.contains("in this order: "), "{about}");
        }
        // One that is there already is not looked for.
        let it = mod_named("mods/b.zip", read).unwrap();
        let have = [shipped_mod("skate-plaza").unwrap()];
        assert_eq!(needed_by(&it, "mods/b.zip", &have, read).len(), 1);
        // An older one than is needed is no help, and that is told.
        c = text("c", "");
        let read = |path: &Path| match path.to_str() {
            Some("mods/b.zip") => Ok(bundle.clone()),
            Some("mods/c.mod") => Ok(c.clone().into_bytes()),
            _ => Err(std::io::ErrorKind::NotFound.into()),
        };
        let problem = tell_of_mod("mods/b.zip", read, None).1.unwrap_err();
        assert!(problem.contains("c 2.0.0 or later"), "{problem}");
    }

    #[test]
    fn mods_that_are_used_together_are_looked_over_together() {
        let both = ["quiet-streets", "skate-plaza"].map(str::to_owned);
        let none = |_: &Path| Err(std::io::ErrorKind::NotFound.into());
        let (about, outcome) = tell_of_mods(&both, none, None);
        assert_eq!(outcome, Ok(()));
        assert!(about.contains("quiet-streets, skate-plaza"), "{about}");
        let twice = ["surveyor", "surveyor"].map(str::to_owned);
        let problem = tell_of_mods(&twice, none, None).1.unwrap_err();
        assert!(problem.contains("another mod with that name"), "{problem}");
    }

    #[test]
    fn a_mod_works_and_a_rogue_one_is_stopped_on_every_engine() {
        let scripts = || -> Box<dyn ow_port_script::ScriptPort> { Box::new(Scripts::new()) };
        let report = check_mods(
            || Box::new(earth_physics_rapier::RapierPhysics::new()),
            scripts,
        )
        .unwrap();
        assert!(report.held_off_m.is_some() && report.compared > 0);
        for engine in [PhysicsChoice::Avian, PhysicsChoice::Jolt] {
            check_mods(|| engine.world().unwrap(), scripts).unwrap();
        }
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

    /// Those of changes, events and panels: a whole mod, and parts for one with a stand.
    #[test]
    fn the_other_examples_of_the_guide_work_too() {
        let guide = include_str!("../../../../docs/modding.md");
        let part = |start: &str| {
            let from = guide.find(&format!("```text\n{start}")).unwrap() + "```text\n".len();
            guide[from..].split("```").next().unwrap()
        };
        let head = "mod a\ntitle A\nversion 1\nfor 1\nplace stand stall 34 -118 0\n";
        let other = format!(
            "{head}may players\n{}{}{}",
            part("event market"),
            part("panel prices"),
            part("mission lost-kite")
        );
        for text in [part("mod night-plaza"), &other] {
            let read = |path: &Path| match path.to_str() {
                Some("a.mod") => Ok(text.as_bytes().to_vec()),
                _ => Err(std::io::ErrorKind::NotFound.into()),
            };
            let (about, outcome) = tell_of_mod("a.mod", read, None);
            assert_eq!(outcome, Ok(()), "{about}");
        }
    }

    #[test]
    fn the_guide_names_every_function_of_a_script() {
        let guide = include_str!("../../../../docs/modding.md");
        for (signature, _) in HOST_FUNCTIONS.iter().chain(&MOD_FUNCTIONS) {
            let name = signature.split('(').next().unwrap_or_default();
            if OF_SCENARIOS.contains(&name) {
                continue;
            }
            assert!(
                guide.contains(&format!("`{signature}`")),
                "the guide does not name {signature}"
            );
        }
        for (signature, _) in MOD_CALLED {
            assert!(guide.contains(&format!("`fn {signature}`")), "{signature}");
        }
        for (what, _) in HAPPENINGS {
            assert!(guide.contains(&format!("`{what}`")), "{what}");
        }
    }
}
