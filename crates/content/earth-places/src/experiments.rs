//! The experiments that ship with the build, so that they can be asked for by name.

use ow_scenario::experiment::Experiment;

/// The name of each experiment that ships, with its text: the files of the `experiments`
/// folder.
pub const SHIPPED: [(&str, &str); 7] = [
    (
        "closed-street",
        include_str!("../../../../experiments/closed-street.experiment"),
    ),
    (
        "pier-crowd",
        include_str!("../../../../experiments/pier-crowd.experiment"),
    ),
    (
        "rush-hour",
        include_str!("../../../../experiments/rush-hour.experiment"),
    ),
    (
        "left-turn-lanes",
        include_str!("../../../../experiments/left-turn-lanes.experiment"),
    ),
    (
        "dark-signals",
        include_str!("../../../../experiments/dark-signals.experiment"),
    ),
    (
        "rain-on-the-promenade",
        include_str!("../../../../experiments/rain-on-the-promenade.experiment"),
    ),
    (
        "earthquake-damage",
        include_str!("../../../../experiments/earthquake-damage.experiment"),
    ),
];

/// The experiment that ships under a name, if there is one.
pub fn shipped_experiment(name: &str) -> Option<Experiment> {
    let (_, text) = SHIPPED.iter().find(|(shipped, _)| *shipped == name)?;
    Experiment::parse(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_experiment_that_ships_reads_and_compares_something() {
        for (name, text) in SHIPPED {
            let experiment = Experiment::parse(text).unwrap_or_else(|why| panic!("{name}: {why}"));
            assert_eq!(experiment.id, name);
            assert!(
                !experiment.about.is_empty(),
                "{name} says nothing of itself"
            );
            assert!(experiment.settings() >= 2, "{name} changes nothing");
            assert!(
                experiment.runs >= 5,
                "{name} has too few runs to tell chance apart"
            );
            assert_eq!(shipped_experiment(name), Some(experiment));
        }
        assert_eq!(shipped_experiment("no-such-thing"), None);
    }
}
