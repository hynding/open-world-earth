//! The missions that people on the streets offer: the files of the `missions`
//! folder, built in so that a browser tab has them too.

use ow_scenario::Scenario;

/// The name of each mission that ships, with its text.
pub const MISSIONS: [(&str, &str); 10] = [
    (
        "ring-in-the-sand",
        include_str!("../../../../missions/ring-in-the-sand.scenario"),
    ),
    (
        "where-theo-goes",
        include_str!("../../../../missions/where-theo-goes.scenario"),
    ),
    (
        "ten-to-curtain",
        include_str!("../../../../missions/ten-to-curtain.scenario"),
    ),
    (
        "down-from-the-ridge",
        include_str!("../../../../missions/down-from-the-ridge.scenario"),
    ),
    (
        "who-waters-the-trees",
        include_str!("../../../../missions/who-waters-the-trees.scenario"),
    ),
    (
        "six-postcards",
        include_str!("../../../../missions/six-postcards.scenario"),
    ),
    (
        "dark-corner",
        include_str!("../../../../missions/dark-corner.scenario"),
    ),
    (
        "after-the-shaking",
        include_str!("../../../../missions/after-the-shaking.scenario"),
    ),
    (
        "red-bags-blue-bags",
        include_str!("../../../../missions/red-bags-blue-bags.scenario"),
    ),
    (
        "one-notebook",
        include_str!("../../../../missions/one-notebook.scenario"),
    ),
];

/// The missions that ship, in the order the phone lists them.
pub fn shipped_missions() -> Vec<Scenario> {
    let read = |(_, text): &(&str, &str)| Scenario::parse(text).ok();
    MISSIONS.iter().filter_map(read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::STARTS;
    use ow_geo::{Geodetic, great_circle_distance_m};

    /// How far from where players start nobody calls out to them, in metres.
    const LEFT_ALONE_M: f64 = 60.0;

    #[test]
    fn every_mission_reads_and_can_end_in_every_way_it_says() {
        for (name, text) in MISSIONS {
            let mission = Scenario::parse(text).unwrap();
            assert_eq!(mission.id, name);
            assert!(mission.is_mission() && mission.start.is_some(), "{name}");
            let endings = mission.plot.endings.len();
            assert!(endings >= 3, "{name} has only {endings} endings");
            assert_eq!(mission.routes().len(), endings, "{name}");
        }
        assert_eq!(shipped_missions().len(), MISSIONS.len());
    }

    #[test]
    fn nobody_calls_out_to_a_player_who_has_just_started() {
        for mission in shipped_missions() {
            let giver = &mission.plot.cast[mission.offered_by().unwrap()];
            let giver = Geodetic::from_degrees(giver.latitude_deg, giver.longitude_deg, 0.0);
            for start in STARTS {
                let at = Geodetic::from_degrees(start.latitude_deg, start.longitude_deg, 0.0);
                let away_m = great_circle_distance_m(giver, at);
                assert!(away_m > LEFT_ALONE_M, "{} by {}", mission.id, start.name);
            }
        }
    }

    #[test]
    fn new_players_are_told_of_every_mission_and_step_in_away_from_them() {
        let newcomers = crate::places::newcomers();
        let (start, _) = newcomers.start.unwrap();
        for mission in shipped_missions() {
            let giver = &mission.plot.cast[mission.offered_by().unwrap()];
            let giver = Geodetic::from_degrees(giver.latitude_deg, giver.longitude_deg, 0.0);
            let is_told = |outing: &ow_runtime::earth::Outing| {
                great_circle_distance_m(giver, outing.at) < 5.0
            };
            assert!(newcomers.outings.iter().any(is_told), "{}", mission.id);
            assert!(great_circle_distance_m(giver, start) > LEFT_ALONE_M);
        }
    }
}
