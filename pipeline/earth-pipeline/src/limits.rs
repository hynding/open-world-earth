//! How much of a region may be guessed, and how far it may be from the real place, before its
//! build fails.

use crate::built::Summary;
use crate::compare::Comparison;

/// What is measured of every build with a built layer, and what of one that has a survey to be
/// compared with. All are shares from 0 to 1.
const KNOWN: &[(&str, &str)] = &[
    ("heights-guessed", "of the heights of buildings are guessed"),
    (
        "roofs-guessed",
        "of the roof shapes of buildings are guessed",
    ),
    ("trees-guessed", "of the trees stand where none is known"),
    (
        "floor-guessed",
        "of the floor of the sea is modelled and was not measured",
    ),
    (
        "tops-out",
        "of the buildings are far higher or lower than measured",
    ),
    (
        "roofs-wrong",
        "of the roofs are flat and should slope, or slope and should be flat",
    ),
    (
        "nothing-there",
        "of the buildings stand where nothing was measured",
    ),
    (
        "roofs-forgotten",
        "roofs for each building were measured where none is built",
    ),
    (
        "cover-off",
        "of the open ground of a block has trees and should have none, or none and should",
    ),
    (
        "trees-low",
        "of their height is missing to the highest trees of a block",
    ),
    (
        "ground-out",
        "of the ground is far higher or lower than measured",
    ),
    (
        "shore-out",
        "of the shore is land and should be sea, or sea and should be land",
    ),
    (
        "colours-out",
        "of the large roofs have another colour than in the picture",
    ),
];

/// One share that was found, by the name that the region file has for it.
pub type Found = (&'static str, f64);

/// What may be at the most.
#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    /// What, by its name.
    pub of: &'static str,
    /// The largest share there may be, 0 to 1.
    pub most: f64,
}

impl Limit {
    /// Reads what follows `at-most` in a region file: a name and a share.
    pub fn parse(rest: &str) -> Result<Self, String> {
        let usage = || "at-most needs what and a share from 0 to 1".to_owned();
        let (name, most) = rest.split_once(' ').ok_or_else(usage)?;
        let known = KNOWN.iter().find(|(known, _)| *known == name);
        let (of, _) = known.ok_or_else(|| {
            let names: Vec<&str> = KNOWN.iter().map(|(name, _)| *name).collect();
            format!("{name} is none of {}", names.join(", "))
        })?;
        let most = most.trim().parse().ok();
        let most = most.filter(|most| (0.0..=1.0).contains(most));
        Ok(Self {
            of,
            most: most.ok_or_else(usage)?,
        })
    }
}

fn share(part: usize, of: usize) -> f64 {
    part as f64 / of.max(1) as f64
}

/// What of a build is guessed, if so large a share of the sea has a modelled floor.
pub fn guessed(built: &Summary, floor_modelled: f64) -> Vec<Found> {
    let trees_guessed = built.trees.saturating_sub(built.trees_measured);
    vec![
        (
            "heights-guessed",
            share(built.heights_guessed, built.buildings),
        ),
        ("roofs-guessed", share(built.roofs_guessed, built.buildings)),
        ("trees-guessed", share(trees_guessed, built.trees)),
        ("floor-guessed", floor_modelled),
    ]
}

/// What of a build is out.
pub fn out(compared: &Comparison) -> Vec<Found> {
    let trees_low = 1.0 - f64::from(compared.trees_built_m / compared.trees_measured_m.max(0.1));
    vec![
        ("tops-out", compared.tops_out),
        ("roofs-wrong", compared.roofs_wrong),
        (
            "nothing-there",
            share(compared.nothing_there, compared.compared),
        ),
        (
            "roofs-forgotten",
            share(compared.forgotten, compared.compared),
        ),
        ("cover-off", compared.cover_off),
        ("trees-low", trees_low.max(0.0)),
        ("ground-out", compared.ground_out),
        ("shore-out", compared.shore_out),
        ("colours-out", compared.colours_out),
    ]
}

/// What was found to be over its limit, one line each. What has a limit and was not looked at
/// counts as well, so that no limit is passed by taking the survey away.
pub fn broken(limits: &[Limit], found: &[Found]) -> Vec<String> {
    let mut broken = Vec::new();
    for Limit { of, most } in limits {
        let words = KNOWN.iter().find(|(known, _)| known == of);
        let words = words.map_or("", |(_, words)| words);
        match found.iter().find(|(name, _)| name == of) {
            None => broken.push(format!("{of} has a limit and was not measured")),
            Some((_, share)) if share > most => broken.push(format!(
                "{of}: {:.1} in 100 {words}, and {:.1} may",
                share * 100.0,
                most * 100.0
            )),
            Some(_) => {}
        }
    }
    broken
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_is_a_known_name_and_a_share() {
        let limit = Limit::parse("tops-out 0.05").unwrap();
        assert_eq!((limit.of, limit.most), ("tops-out", 0.05));
        for wrong in ["tops-out", "tops-out 5", "tops-out x", "tops 0.1"] {
            assert!(Limit::parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn what_is_over_its_limit_or_was_not_looked_at_is_told() {
        let limits = [
            Limit::parse("tops-out 0.05").unwrap(),
            Limit::parse("heights-guessed 0.1").unwrap(),
            Limit::parse("cover-off 0.2").unwrap(),
        ];
        let found = [("tops-out", 0.06), ("heights-guessed", 0.1)];
        let broken = broken(&limits, &found);
        assert_eq!(broken.len(), 2, "{broken:?}");
        assert!(broken[0].starts_with("tops-out: 6.0 in 100"));
        assert!(broken[1].contains("not measured"));
    }

    #[test]
    fn every_name_is_found_in_a_build_that_was_compared() {
        let mut found = guessed(&Summary::default(), 0.0);
        found.extend(out(&Comparison::default()));
        let names: Vec<&str> = found.iter().map(|(name, _)| *name).collect();
        assert!(
            names.iter().eq(KNOWN.iter().map(|(name, _)| name)),
            "{names:?}"
        );
    }

    #[test]
    fn a_town_of_guesses_is_over_any_limit() {
        let built = Summary {
            buildings: 10,
            heights_guessed: 9,
            roofs_guessed: 10,
            trees: 4,
            trees_measured: 1,
            ..Summary::default()
        };
        let shares: Vec<f64> = guessed(&built, 0.0)
            .iter()
            .map(|(_, share)| *share)
            .collect();
        assert_eq!(shares, [0.9, 1.0, 0.75, 0.0]);
    }
}
