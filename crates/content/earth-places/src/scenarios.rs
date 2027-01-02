//! The scenarios that ship with the build, so that they can be asked for by
//! name, in a browser tab too, which reads no scenario files.

use ow_scenario::Scenario;

/// The place to practise in, at the airport: what somebody finds under the things to do.
pub const PRACTICE: &str = include_str!("../../../../scenarios/try-it-out.scenario");

/// The name of a scenario file in a folder of this repository, with its text.
macro_rules! shipped {
    ($folder:literal, $name:literal) => {
        (
            $name,
            include_str!(concat!("../../../../", $folder, "/", $name, ".scenario")),
        )
    };
}
pub(crate) use shipped;

/// The name of each scenario that ships, with its text: the files of the
/// `scenarios` folder. A new one goes beside those it is like rather than at the end: two
/// branches that each add one then seldom meet.
pub const SHIPPED: &[(&str, &str)] = &[
    shipped!("scenarios", "beach-sprint"),
    shipped!("scenarios", "pier-triathlon"),
    shipped!("scenarios", "pier-slalom"),
    shipped!("scenarios", "sand-landing"),
    shipped!("scenarios", "coast-drive"),
    shipped!("scenarios", "gift-run"),
    shipped!("scenarios", "higher-ground"),
    shipped!("scenarios", "hospital-flight"),
    // The storm run with its script in WebAssembly text; the folder has the same one in Rhai.
    (
        "storm-run",
        include_str!("../../../../scenarios/storm-run-wasm.scenario"),
    ),
    ("try-it-out", PRACTICE),
    shipped!("scenarios", "what-if-bridge-falls"),
    shipped!("scenarios", "what-if-car-fire"),
    shipped!("scenarios", "what-if-dark-quarter"),
    shipped!("scenarios", "what-if-earthquake"),
    shipped!("scenarios", "what-if-gas-explosion"),
    shipped!("scenarios", "what-if-gas-leak"),
    shipped!("scenarios", "what-if-power-cut"),
    shipped!("scenarios", "what-if-storm-surge"),
    shipped!("scenarios", "what-if-tree-fire"),
    shipped!("scenarios", "what-if-tsunami"),
    shipped!("scenarios", "what-if-water-main"),
    shipped!("scenarios", "what-if-waterspout"),
];

/// The scenario or the mission that ships under a name, if there is one.
pub fn shipped_scenario(name: &str) -> Option<Scenario> {
    let (_, text) =
        (SHIPPED.iter().chain(crate::missions::MISSIONS)).find(|(shipped, _)| *shipped == name)?;
    Scenario::parse(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scenario_and_mission_of_the_folders_ships() {
        for (folder, shipped) in [
            ("scenarios", SHIPPED),
            ("missions", crate::missions::MISSIONS),
        ] {
            let path = format!("{}/../../../{folder}", env!("CARGO_MANIFEST_DIR"));
            for file in std::fs::read_dir(path).unwrap() {
                let name = file.unwrap().file_name().into_string().unwrap();
                // The one in WebAssembly ships as the storm run itself.
                let Some(name) = name
                    .strip_suffix(".scenario")
                    .map(|it| it.trim_end_matches("-wasm"))
                else {
                    continue;
                };
                assert!(shipped.iter().any(|(known, _)| *known == name), "{name}");
            }
        }
    }
    use ow_scenario::Medal;

    #[test]
    fn every_scenario_that_ships_reads_and_goes_by_its_own_name() {
        for (name, text) in SHIPPED {
            let scenario = Scenario::parse(text).unwrap();
            assert!(scenario.id.starts_with(name), "{name} is {}", scenario.id);
            assert_eq!(shipped_scenario(name), Some(scenario));
        }
        assert_eq!(shipped_scenario("no-such-thing"), None);
    }

    #[test]
    fn every_timed_scenario_has_a_start_and_all_three_medals() {
        let mut timed = 0;
        for (name, text) in SHIPPED {
            let scenario = Scenario::parse(text).unwrap();
            if !scenario.timing.is_timed() {
                continue;
            }
            timed += 1;
            assert!(scenario.start.is_some(), "{name}");
            for medal in Medal::ALL {
                assert!(scenario.timing.medal_s(medal).is_some(), "{name}");
            }
        }
        assert_eq!(timed, 8);
    }
}
