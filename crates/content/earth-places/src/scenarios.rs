//! The scenarios that ship with the build, so that they can be asked for by
//! name, in a browser tab too, which reads no scenario files.

use ow_scenario::Scenario;

/// The place to practise in, at the airport: what somebody finds under the things to do.
pub const PRACTICE: &str = include_str!("../../../../scenarios/try-it-out.scenario");

/// The name of each scenario that ships, with its text: the files of the
/// `scenarios` folder.
pub const SHIPPED: [(&str, &str); 20] = [
    (
        "beach-sprint",
        include_str!("../../../../scenarios/beach-sprint.scenario"),
    ),
    (
        "pier-triathlon",
        include_str!("../../../../scenarios/pier-triathlon.scenario"),
    ),
    (
        "pier-slalom",
        include_str!("../../../../scenarios/pier-slalom.scenario"),
    ),
    (
        "sand-landing",
        include_str!("../../../../scenarios/sand-landing.scenario"),
    ),
    (
        "coast-drive",
        include_str!("../../../../scenarios/coast-drive.scenario"),
    ),
    (
        "gift-run",
        include_str!("../../../../scenarios/gift-run.scenario"),
    ),
    (
        "higher-ground",
        include_str!("../../../../scenarios/higher-ground.scenario"),
    ),
    (
        "hospital-flight",
        include_str!("../../../../scenarios/hospital-flight.scenario"),
    ),
    // The storm run with its script in WebAssembly text; the folder has
    // the same one in Rhai.
    (
        "storm-run",
        include_str!("../../../../scenarios/storm-run-wasm.scenario"),
    ),
    ("try-it-out", PRACTICE),
    (
        "what-if-bridge-falls",
        include_str!("../../../../scenarios/what-if-bridge-falls.scenario"),
    ),
    (
        "what-if-car-fire",
        include_str!("../../../../scenarios/what-if-car-fire.scenario"),
    ),
    (
        "what-if-dark-quarter",
        include_str!("../../../../scenarios/what-if-dark-quarter.scenario"),
    ),
    (
        "what-if-earthquake",
        include_str!("../../../../scenarios/what-if-earthquake.scenario"),
    ),
    (
        "what-if-gas-explosion",
        include_str!("../../../../scenarios/what-if-gas-explosion.scenario"),
    ),
    (
        "what-if-gas-leak",
        include_str!("../../../../scenarios/what-if-gas-leak.scenario"),
    ),
    (
        "what-if-power-cut",
        include_str!("../../../../scenarios/what-if-power-cut.scenario"),
    ),
    (
        "what-if-storm-surge",
        include_str!("../../../../scenarios/what-if-storm-surge.scenario"),
    ),
    (
        "what-if-tree-fire",
        include_str!("../../../../scenarios/what-if-tree-fire.scenario"),
    ),
    (
        "what-if-tsunami",
        include_str!("../../../../scenarios/what-if-tsunami.scenario"),
    ),
    (
        "what-if-water-main",
        include_str!("../../../../scenarios/what-if-water-main.scenario"),
    ),
    (
        "what-if-waterspout",
        include_str!("../../../../scenarios/what-if-waterspout.scenario"),
    ),
];

/// The scenario or the mission that ships under a name, if there is one.
pub fn shipped_scenario(name: &str) -> Option<Scenario> {
    let (_, text) =
        (SHIPPED.iter().chain(&crate::missions::MISSIONS)).find(|(shipped, _)| *shipped == name)?;
    Scenario::parse(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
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
