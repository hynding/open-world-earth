//! The mods that ship with the build, so that they can be asked for by name,
//! in a browser tab too, which reads no files. They are also the examples of
//! the guide in `docs/modding.md`.

use crate::Scripts;
use ow_geo::Geodetic;
use ow_mods::Mod;
use ow_runtime::play::{PlayConfig, PlayServer, look_over_mod};

/// The name of each mod that ships, with its text: the files of the `mods`
/// folder.
pub const SHIPPED: [(&str, &str); 3] = [
    (
        "skate-plaza",
        include_str!("../../../../mods/skate-plaza.mod"),
    ),
    (
        "quiet-streets",
        include_str!("../../../../mods/quiet-streets.mod"),
    ),
    ("surveyor", include_str!("../../../../mods/surveyor.mod")),
];

/// The mod that ships under a name, if there is one.
pub fn shipped_mod(name: &str) -> Option<Mod> {
    let (_, text) = SHIPPED.iter().find(|(shipped, _)| *shipped == name)?;
    Mod::parse(text).ok()
}

/// Every rule there is with its value, one `name value` to a line, as a mod or
/// a file of rules writes them.
pub fn every_rule() -> String {
    let start = Geodetic::new(0.0, 0.0, 0.0);
    PlayServer::new(PlayConfig::free_play(start, 0.0))
        .rules_in_force()
        .to_text()
}

/// Looks over a mod written in `text` with the scripting adapters of this
/// build: a few lines on what it is and holds, and one for each thing that
/// is wrong with it.
pub fn check_mod(text: &str) -> Result<(String, Vec<String>), String> {
    let it = Mod::parse(text).map_err(|error| error.to_string())?;
    let seen = look_over_mod(&it, &mut Scripts::new());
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
    Ok((about, seen.problems))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_runtime::play::check::check_mods;
    use ow_runtime::play::{HOST_FUNCTIONS, MOD_CALLED, MOD_FUNCTIONS};

    #[test]
    fn every_mod_that_ships_is_without_fault() {
        for (name, text) in SHIPPED {
            assert_eq!(shipped_mod(name).unwrap().id, name);
            let (about, problems) = check_mod(text).unwrap();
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
            let (_, problems) = check_mod(&text).unwrap();
            assert!(
                problems.len() == 1 && problems[0].contains(fault),
                "{problems:?}"
            );
        }
        assert!(check_mod("mod a\nmodel x\n").is_err());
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
        let (about, problems) = check_mod(&text).unwrap();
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
