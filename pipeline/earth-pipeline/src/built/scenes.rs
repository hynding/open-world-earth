//! Groups of things that belong together, set out round a place on open grass: a film being
//! shot, an evening of cinema or a concert in the park, a fair, the first night of a film, a
//! garden to sit still in, a place to play, and a course for dogs.

use super::picnics::{Plan, bound};
use super::{City, Position, Row, Shape, area_m2, chance, inside, seed_of, shape, text};
use ow_built::OutdoorKind;

/// One thing of a scene: what it is, how far to the right of the scene's middle and ahead of it
/// it stands, in metres, and how far round to the right its front is turned, in degrees.
type Part = (OutdoorKind, f64, f64, f64);

/// A film shoot: a front of a house that is played before, lamps and cameras round it, and the
/// trailers behind them.
const FILM_SHOOT: &[Part] = &[
    (OutdoorKind::FalseFront, 0.0, 8.0, 180.0),
    (OutdoorKind::CameraDolly, -0.6, 0.0, 0.0),
    (OutdoorKind::FilmCamera, 2.4, 1.0, -20.0),
    (OutdoorKind::FilmLight, -4.0, 4.0, 45.0),
    (OutdoorKind::SoftLight, 4.0, 4.0, -45.0),
    (OutdoorKind::BounceBoard, 5.4, 7.6, -80.0),
    (OutdoorKind::SoundCart, 3.4, -1.6, 0.0),
    (OutdoorKind::DirectorsChair, -2.8, -2.6, 0.0),
    (OutdoorKind::DirectorsChair, -3.8, -2.4, 10.0),
    (OutdoorKind::Clapperboard, 1.3, 1.6, 0.0),
    (OutdoorKind::CameraCrane, -7.6, 0.6, 30.0),
    (OutdoorKind::MonitorTent, 7.4, -4.0, 0.0),
    (OutdoorKind::WindMachine, -6.2, 7.6, 90.0),
    (OutdoorKind::StarTrailer, -7.0, -10.5, 0.0),
    (OutdoorKind::StarTrailer, -2.6, -10.5, 0.0),
    (OutdoorKind::CostumeRail, 2.2, -8.4, 0.0),
    (OutdoorKind::MakeupStation, 4.8, -8.4, 0.0),
    (OutdoorKind::CrewFoodTable, 8.2, -9.0, -90.0),
    (OutdoorKind::FilmGenerator, 11.6, -11.0, 0.0),
];

/// A film shown outdoors, and where people sit before the screen.
const CINEMA: &[Part] = &[
    (OutdoorKind::OutdoorFilmScreen, 0.0, 9.0, 180.0),
    (OutdoorKind::RowOfFoldingChairs, -1.6, 0.0, 0.0),
    (OutdoorKind::RowOfFoldingChairs, 1.6, 0.0, 0.0),
    (OutdoorKind::RowOfFoldingChairs, -1.6, -1.5, 0.0),
    (OutdoorKind::RowOfFoldingChairs, 1.6, -1.5, 0.0),
    (OutdoorKind::PicnicBlanket, -2.4, 3.4, 170.0),
    (OutdoorKind::PicnicBlanket, 1.8, 3.8, 190.0),
    (OutdoorKind::PicnicBlanket, 4.6, 2.4, 150.0),
    (OutdoorKind::CottonCandyCart, -6.0, -1.0, 60.0),
    (OutdoorKind::SoundCart, 0.0, -4.0, 0.0),
];

/// A stage for somebody to play or to speak on, and where people sit before it.
const STAGE: &[Part] = &[
    (OutdoorKind::PartyStage, 0.0, 8.0, 180.0),
    (OutdoorKind::StageTruss, 0.0, 10.6, 180.0),
    (OutdoorKind::PressMicrophones, 0.0, 5.0, 180.0),
    (OutdoorKind::RowOfFoldingChairs, -1.6, 0.0, 0.0),
    (OutdoorKind::RowOfFoldingChairs, 1.6, 0.0, 0.0),
    (OutdoorKind::RowOfFoldingChairs, -1.6, -1.5, 0.0),
    (OutdoorKind::RowOfFoldingChairs, 1.6, -1.5, 0.0),
    (OutdoorKind::RowOfFoldingChairs, 0.0, -3.0, 0.0),
    (OutdoorKind::SoundCart, 0.0, -5.0, 0.0),
];

/// A course that dogs run with their owners.
const DOG_COURSE: &[Part] = &[
    (OutdoorKind::DogHurdle, 0.0, 0.0, 0.0),
    (OutdoorKind::DogTunnel, -4.2, 2.6, 20.0),
    (OutdoorKind::DogAFrame, 4.4, 2.0, -10.0),
    (OutdoorKind::DogWeavePoles, 0.0, 6.0, 90.0),
    (OutdoorKind::DogTyreJump, -5.6, -3.0, 30.0),
    (OutdoorKind::DogWalkPlank, 5.0, -4.2, 60.0),
    (OutdoorKind::DogSeesaw, 0.0, -4.6, 90.0),
    (OutdoorKind::DogDrinkingPost, -7.6, 6.6, 0.0),
];

/// A fair that has come to town for a few days.
const FAIR: &[Part] = &[
    (OutdoorKind::HutWithStripedRoof, 0.0, -11.0, 180.0),
    (OutdoorKind::RingTheBellTower, -5.5, -7.0, 60.0),
    (OutdoorKind::MirrorThatBendsYou, 5.2, -7.6, -60.0),
    (OutdoorKind::SmallCarousel, 0.0, 0.0, 0.0),
    (OutdoorKind::CupsThatSpin, -8.5, 1.5, 0.0),
    (OutdoorKind::BoatThatSwingsHigh, 9.0, 1.5, -90.0),
    (OutdoorKind::SlideRoundATower, 0.0, 9.0, 180.0),
    (OutdoorKind::DucksToHook, -6.4, 8.2, 0.0),
    (OutdoorKind::TentOfAFortuneTeller, 6.6, 9.0, 200.0),
    (OutdoorKind::StallOfPaperStars, 11.5, -5.5, -70.0),
    (OutdoorKind::SpunSugarCart, -10.5, -6.0, 70.0),
    (OutdoorKind::RowOfPinwheels, 2.6, -9.6, 180.0),
];

/// A garden to sit still in: raked gravel, a low table, a red gate and a tea house.
const STILL_GARDEN: &[Part] = &[
    (OutdoorKind::GateOfDragons, 0.0, -13.0, 180.0),
    (OutdoorKind::RedWoodenGate, 0.0, -9.0, 180.0),
    (OutdoorKind::GardenOfRakedGravel, -3.4, -2.0, 90.0),
    (OutdoorKind::BridgeLikeABow, 3.6, -2.6, 20.0),
    (OutdoorKind::TeaHouse, 0.0, 7.0, 180.0),
    (OutdoorKind::TowerOfStoneRoofs, -5.6, 2.6, 0.0),
    (OutdoorKind::CalmStoneFace, 5.6, 2.4, 200.0),
    (OutdoorKind::BallsOfMoss, -2.6, 1.8, 0.0),
    (OutdoorKind::BambooThatTips, 2.4, 1.6, 0.0),
    (OutdoorKind::SeatByAStoneTable, 6.4, -5.6, 0.0),
    (OutdoorKind::CurtainOfWillow, -7.6, -5.8, 0.0),
    (OutdoorKind::StoneLantern, 2.4, -6.6, 180.0),
];

/// The first night of a film: lamps that sweep the sky, its bills, and prizes to be won.
const PREMIERE: &[Part] = &[
    (OutdoorKind::GoldenWinner, 0.0, 5.0, 180.0),
    (OutdoorKind::BillsOfComingFilms, -4.2, 5.4, 170.0),
    (OutdoorKind::ReelOfFilmInBronze, 4.2, 5.4, 190.0),
    (OutdoorKind::LampThatSweepsTheSky, -7.4, 0.0, 30.0),
    (OutdoorKind::LampThatSweepsTheSky, 7.4, 0.0, -30.0),
    (OutdoorKind::StarInThePavement, -1.2, 2.0, 180.0),
    (OutdoorKind::StarInThePavement, 1.2, 2.0, 180.0),
    (OutdoorKind::StarInThePavement, -1.2, -0.4, 180.0),
    (OutdoorKind::StarInThePavement, 1.2, -0.4, 180.0),
    (OutdoorKind::HandsInCement, 0.0, -2.8, 180.0),
    (OutdoorKind::BoxForTickets, -4.6, -4.0, 180.0),
    (OutdoorKind::RowOfCanvasChairs, 4.6, -4.0, 0.0),
    (OutdoorKind::SignForAFilmCrew, 2.0, -6.0, 180.0),
];

/// Sand with pieces to climb on and sails over it.
const PLAY_SAND: &[Part] = &[
    (OutdoorKind::SailsOverTheSand, 0.0, 0.0, 0.0),
    (OutdoorKind::ShipToClimb, 0.0, 6.0, 180.0),
    (OutdoorKind::RocketToClimb, -6.4, 1.0, 0.0),
    (OutdoorKind::BasketSwing, 6.4, 1.0, 90.0),
    (OutdoorKind::MushroomsToHopOn, -4.0, -4.4, 20.0),
    (OutdoorKind::TortoiseToClimb, 3.6, -4.0, -30.0),
    (OutdoorKind::PipesThatSing, 0.0, -6.4, 180.0),
];

/// How many places are tried for the middle of each scene.
const TRIES: u64 = 60;
/// The share of a scene's things that must have room for it to be set out at all.
const LEAST_SHARE: f64 = 0.75;
/// The smallest park a film is shot in and the smallest something is shown or played in, in
/// square metres, and how likely each is there.
const SHOOT_FROM_M2: f64 = 12_000.0;
const SHOOT_SHARE: f64 = 0.35;
const SHOW_FROM_M2: f64 = 6_000.0;
const CINEMA_SHARE: f64 = 0.25;
const STAGE_SHARE: f64 = 0.2;
/// The same of a fair and a premiere, of which a park has one at most, of a garden to sit still
/// in, and of a place to play.
const FAIR_FROM_M2: f64 = 9_000.0;
const FAIR_SHARE: f64 = 0.3;
const PREMIERE_SHARE: f64 = 0.15;
const GARDEN_FROM_M2: f64 = 3_500.0;
const GARDEN_SHARE: f64 = 0.3;
const PLAY_FROM_M2: f64 = 4_500.0;
const PLAY_SHARE: f64 = 0.25;
/// The smallest dog park that has a course, in square metres.
const COURSE_FROM_M2: f64 = 500.0;

impl City<'_> {
    /// Sets scenes out in the parks, from land use rows. Call once the buildings, the roads and
    /// everything else that stands about are in.
    pub fn add_scenes(&mut self, land_use: &[Row]) {
        for row in land_use {
            let is_for_dogs = match text(row, "class") {
                Some("dog_park") => true,
                Some("park" | "recreation_ground") => false,
                _ => continue,
            };
            let Some(Shape::Areas(areas)) = shape(row) else {
                continue;
            };
            for park in areas.iter().filter_map(|rings| rings.first()) {
                let Some(corner) = park.first() else { continue };
                let seed = seed_of(*corner).rotate_left(41);
                let wide_m2 = area_m2(&self.metric, park).abs();
                if is_for_dogs {
                    if wide_m2 > COURSE_FROM_M2 {
                        self.set_out(park, DOG_COURSE, seed);
                    }
                    continue;
                }
                if wide_m2 > SHOOT_FROM_M2 && chance(seed, 0) < SHOOT_SHARE {
                    self.set_out(park, FILM_SHOOT, seed ^ 1);
                }
                if wide_m2 > SHOW_FROM_M2 && chance(seed, 1) < CINEMA_SHARE + STAGE_SHARE {
                    let is_film = chance(seed, 1) < CINEMA_SHARE;
                    self.set_out(park, if is_film { CINEMA } else { STAGE }, seed ^ 2);
                }
                let visits = chance(seed, 5);
                if wide_m2 > FAIR_FROM_M2 && visits < FAIR_SHARE + PREMIERE_SHARE {
                    let is_fair = visits < FAIR_SHARE;
                    self.set_out(park, if is_fair { FAIR } else { PREMIERE }, seed ^ 3);
                }
                if wide_m2 > GARDEN_FROM_M2 && chance(seed, 6) < GARDEN_SHARE {
                    self.set_out(park, STILL_GARDEN, seed ^ 4);
                }
                if wide_m2 > PLAY_FROM_M2 && chance(seed, 7) < PLAY_SHARE {
                    self.set_out(park, PLAY_SAND, seed ^ 5);
                }
            }
        }
    }

    /// Sets a scene out somewhere on a piece of land, as much of it as has room, or nothing.
    fn set_out(&mut self, land: &[Position], scene: &[Part], seed: u64) {
        let corners: Vec<Plan> = land.iter().map(|at| self.metric.metres(*at)).collect();
        let wide = (bound(&corners, |at| at.0), bound(&corners, |at| at.1));
        let (there, taken) = (self.in_the_way(wide), self.taken_in(wide));
        let has_most = |placed: usize| placed as f64 >= scene.len() as f64 * LEAST_SHARE;
        for attempt in 0..TRIES {
            let draw = |salt: u64| chance(seed, attempt * 4 + salt + 2);
            let share = |(low, high): (f64, f64), drawn: f64| low + (high - low) * drawn;
            let middle = (share(wide.0, draw(0)), share(wide.1, draw(1)));
            let way_rad = draw(2) * std::f64::consts::TAU;
            if !inside(&corners, middle) {
                continue;
            }
            let (sin, cos) = way_rad.sin_cos();
            let placed: Vec<(OutdoorKind, Plan, f64)> = scene
                .iter()
                .map(|(kind, right_m, ahead_m, turn_deg)| {
                    let at = (
                        middle.0 + cos * right_m + sin * ahead_m,
                        middle.1 - sin * right_m + cos * ahead_m,
                    );
                    (*kind, at, way_rad + turn_deg.to_radians())
                })
                .filter(|(kind, at, _)| {
                    inside(&corners, *at) && self.can_stand(&there, taken.iter(), *kind, *at)
                })
                .collect();
            if has_most(placed.len()) {
                for (kind, at, heading_rad) in placed {
                    self.stand(kind, at, heading_rad);
                }
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::{at, square};
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use ow_built::FittingKind;
    use ow_geo::GeoRect;

    #[test]
    fn a_dog_park_has_a_course_and_nothing_of_a_scene_is_in_another() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_scenes(&[square("dog_park", (0.0, 0.0), 60.0)]);
        assert!(city.standing.len() >= 6, "{}", city.standing.len());
        let middle = city.metric.metres(at(0.0, 0.0));
        for thing in &city.standing {
            let here = (thing.point.longitude_deg, thing.point.latitude_deg);
            let here = city.metric.metres(here);
            let off = (here.0 - middle.0).abs().max((here.1 - middle.1).abs());
            assert!(off < 60.0, "{thing:?}");
        }
        let all = [FILM_SHOOT, CINEMA, STAGE, DOG_COURSE];
        let later = [FAIR, STILL_GARDEN, PREMIERE, PLAY_SAND];
        for scene in all.into_iter().chain(later) {
            for (number, one) in scene.iter().enumerate() {
                for other in scene.iter().skip(number + 1) {
                    // The narrower way of each is free to be beside the other.
                    let half_m = |kind: OutdoorKind| {
                        let (long, deep, _) = FittingKind::Outdoor(kind).size_m();
                        long.min(deep) * 0.5
                    };
                    let apart_m = (one.1 - other.1).hypot(one.2 - other.2);
                    let least_m = half_m(one.0) + half_m(other.0);
                    assert!(apart_m > least_m, "{one:?} {other:?}");
                }
            }
        }
    }
}
