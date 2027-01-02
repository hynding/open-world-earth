//! What stands before places that want to be seen from a car, which the source does not have: a
//! doughnut as large as a car, a bowling pin on a pole, the stars in the pavement before a
//! cinema, lanterns and lions before restaurants.
//!
//! The source says what a place is, and nothing of these. Each is our estimate.

use super::picnics::Plan;
use super::shore_things::reach_m;
use super::{City, Position, Row, Shape, chance, seed_of, shape, to_stretch};
use crate::sources::overture::column;
use earth_table_parquet::Value;
use ow_built::{FittingKind, OutdoorKind};
use std::f64::consts::FRAC_PI_2;

/// What a place of some categories may have before it, and the share of such places that do.
struct Shown {
    categories: &'static [&'static str],
    share: f64,
    kinds: &'static [OutdoorKind],
}

/// The signs and other things of places, by category.
const SHOWN: &[Shown] = &[
    Shown {
        categories: &["donuts", "bakery"],
        share: 0.35,
        kinds: &[OutdoorKind::GiantDoughnut],
    },
    Shown {
        categories: &["hot_dog_restaurant", "fast_food_restaurant", "food_stand"],
        share: 0.3,
        kinds: &[OutdoorKind::GiantHotDog],
    },
    Shown {
        categories: &[
            "ice_cream_shop",
            "frozen_yoghurt_shop",
            "ice_cream_and_frozen_yoghurt",
            "desserts",
        ],
        share: 0.5,
        kinds: &[OutdoorKind::GiantIceCream],
    },
    Shown {
        categories: &["bowling_alley", "arcade", "arts_and_entertainment"],
        share: 0.12,
        kinds: &[OutdoorKind::ArrowAndBowlingPin],
    },
    Shown {
        categories: &["motel", "inn", "hostel"],
        share: 1.0,
        kinds: &[OutdoorKind::MotelSign],
    },
    Shown {
        categories: &["hotel"],
        share: 0.1,
        kinds: &[OutdoorKind::MotelSign],
    },
    Shown {
        categories: &[
            "diner",
            "breakfast_and_brunch_restaurant",
            "burger_restaurant",
        ],
        share: 0.3,
        kinds: &[OutdoorKind::SpaceAgeDinerSign],
    },
    Shown {
        categories: &["shoe_store", "western_apparel", "leather_goods"],
        share: 0.3,
        kinds: &[OutdoorKind::GiantBoot],
    },
    Shown {
        categories: &["car_wash", "automotive_repair", "auto_detailing"],
        share: 0.3,
        kinds: &[OutdoorKind::CarWashStarSign],
    },
    Shown {
        categories: &["surf_shop", "surfing", "surfing_school", "surfboard_rental"],
        share: 1.0,
        kinds: &[OutdoorKind::GiantSurfer, OutdoorKind::BoardsAndAChalkSign],
    },
    Shown {
        categories: &["cinema", "movie_theater", "theatre", "theater"],
        share: 1.0,
        kinds: &[
            OutdoorKind::BillsOfComingFilms,
            OutdoorKind::HandsInCement,
            OutdoorKind::BoxForTickets,
            OutdoorKind::LampThatSweepsTheSky,
        ],
    },
    Shown {
        categories: &["movie_television_studio", "video_film_production"],
        share: 0.4,
        kinds: &[
            OutdoorKind::GoldenWinner,
            OutdoorKind::ReelOfFilmInBronze,
            OutdoorKind::SignForAFilmCrew,
            OutdoorKind::TowerOfWaterForAStudio,
            OutdoorKind::RowOfCanvasChairs,
        ],
    },
    Shown {
        categories: &[
            "chinese_restaurant",
            "asian_restaurant",
            "dim_sum_restaurant",
        ],
        share: 0.5,
        kinds: &[
            OutdoorKind::PoleOfRedLanterns,
            OutdoorKind::LionOnADrum,
            OutdoorKind::GateOfDragons,
        ],
    },
    Shown {
        categories: &[
            "japanese_restaurant",
            "sushi_restaurant",
            "ramen_restaurant",
        ],
        share: 0.4,
        kinds: &[
            OutdoorKind::ShopFrontWithCurtains,
            OutdoorKind::RedWoodenGate,
        ],
    },
    Shown {
        categories: &["mexican_restaurant", "latin_american_restaurant"],
        share: 0.35,
        kinds: &[
            OutdoorKind::StallOfPaperStars,
            OutdoorKind::ArchOfPaperFlowers,
            OutdoorKind::GreatOilJar,
        ],
    },
    Shown {
        categories: &["art_gallery", "art_museum", "arts_and_crafts", "art_school"],
        share: 0.3,
        kinds: &[
            OutdoorKind::WallOfPaintedBirds,
            OutdoorKind::RoosterOfScrap,
            OutdoorKind::PavingWithASun,
        ],
    },
    Shown {
        categories: &["bookstore", "print_media", "comic_books_store"],
        share: 0.5,
        kinds: &[OutdoorKind::NewsstandOfTheWorld],
    },
    Shown {
        categories: &[
            "nursery_and_gardening",
            "garden_center",
            "florist",
            "flowers_and_gifts_shop",
        ],
        share: 0.6,
        kinds: &[
            OutdoorKind::CartWithPlants,
            OutdoorKind::PottedTreesInRows,
            OutdoorKind::TablesOfSeedlings,
            OutdoorKind::HeapOfClayPots,
        ],
    },
    Shown {
        categories: &["cafe", "coffee_shop", "tea_room"],
        share: 0.12,
        kinds: &[OutdoorKind::CafePair],
    },
    Shown {
        categories: &["church_cathedral", "catholic_church"],
        share: 0.25,
        kinds: &[
            OutdoorKind::BellOnABentPost,
            OutdoorKind::TiledStarFountain,
            OutdoorKind::TiledBench,
            OutdoorKind::IronCandleTree,
        ],
    },
    Shown {
        categories: &[
            "buddhist_temple",
            "spas",
            "yoga_studio",
            "meditation_center",
        ],
        share: 0.3,
        kinds: &[
            OutdoorKind::CalmStoneFace,
            OutdoorKind::BambooThatTips,
            OutdoorKind::TowerOfStoneRoofs,
        ],
    },
    Shown {
        categories: &["fire_department"],
        share: 1.0,
        kinds: &[OutdoorKind::SirenOnAPole, OutdoorKind::TankForHelicopters],
    },
    Shown {
        categories: &["miniature_golf_course"],
        share: 1.0,
        kinds: &[
            OutdoorKind::SmallWindmillHole,
            OutdoorKind::SmallWindmillHole,
            OutdoorKind::SmallWindmillHole,
        ],
    },
    Shown {
        categories: &["indoor_golf_center", "golf_instructor", "golf_equipment"],
        share: 0.8,
        kinds: &[
            OutdoorKind::MatsToPractiseOn,
            OutdoorKind::NetToDriveInto,
            OutdoorKind::BagOnItsLegs,
        ],
    },
    Shown {
        categories: &["lumber_yard", "hardware_store", "building_supply_store"],
        share: 0.5,
        kinds: &[
            OutdoorKind::BundlesOfPlanks,
            OutdoorKind::DoorsAndWindowsWaiting,
            OutdoorKind::BaysOfMulch,
        ],
    },
    Shown {
        categories: &[
            "fruits_and_vegetables",
            "farmers_market",
            "farm",
            "urban_farm",
        ],
        share: 0.5,
        kinds: &[OutdoorKind::CratesOfOranges],
    },
    Shown {
        categories: &["preschool", "day_care_preschool", "childrens_museum"],
        share: 0.5,
        kinds: &[
            OutdoorKind::PlayhouseWithAPorch,
            OutdoorKind::KitchenForMud,
            OutdoorKind::MushroomsToHopOn,
            OutdoorKind::TortoiseToClimb,
        ],
    },
    Shown {
        categories: &["amusement_park", "carnival"],
        share: 1.0,
        kinds: &[
            OutdoorKind::HutWithStripedRoof,
            OutdoorKind::RingTheBellTower,
            OutdoorKind::MirrorThatBendsYou,
        ],
    },
];

/// Cinemas and theatres have stars in the pavement before them: how many, how far apart their
/// middles are and how far beyond the edge of the street, in metres.
const HAVE_STARS: [&str; 4] = ["cinema", "movie_theater", "theatre", "theater"];
const STARS: u8 = 6;
const STARS_APART_M: f64 = 2.4;
const STARS_OFF_EDGE_M: f64 = 1.9;
/// How far two cinemas with stars are apart at least, in metres: one is often several places.
const STARRED_APART_M: f64 = 70.0;
/// The most large signs of one kind are this far apart at least, in metres.
const SAME_APART_M: f64 = 220.0;
/// How far from the place its things are looked for, in metres, how many places are tried, and
/// how far beyond the edge of a street its front is at most. Further in is a garden.
const WITHIN_M: f64 = 38.0;
const TRIES: u64 = 90;
const BY_THE_STREET_M: f64 = 6.0;
/// How far from a wall they keep, and from the edges of paths and of streets, in metres.
const OFF_M: (f64, f64, f64) = (0.6, 2.6, 0.5);
/// And from a fence, in metres.
const FENCES_M: f64 = 0.2;

fn category(row: &Row) -> Option<&str> {
    column(row, "categories")
        .and_then(|categories| categories.get("primary"))
        .and_then(Value::as_str)
}

impl City<'_> {
    /// Puts signs and other things before the places that have them, from place rows. Call once
    /// the buildings, the roads and everything else that stands about are in.
    pub fn add_place_signs(&mut self, rows: &[Row]) {
        let mut had: Vec<(OutdoorKind, Plan)> = Vec::new();
        let mut starred: Vec<Plan> = Vec::new();
        for row in rows {
            let (Some(category), Some(Shape::Point(place))) = (category(row), shape(row)) else {
                continue;
            };
            if !self.within(place) {
                continue;
            }
            let here = self.metric.metres(place);
            if HAVE_STARS.contains(&category)
                && starred
                    .iter()
                    .all(|other| far_m(*other, here) > STARRED_APART_M)
                && self.lay_stars(here)
            {
                starred.push(here);
            }
            let seed = seed_of(place).rotate_left(47);
            let meant = (SHOWN.iter()).find(|shown| shown.categories.contains(&category));
            let Some(shown) = meant.filter(|shown| chance(seed, 0) < shown.share) else {
                continue;
            };
            // One of those it may have, and another beside it at some places.
            let first = (chance(seed, 1) * shown.kinds.len() as f64) as usize;
            let count = if chance(seed, 2) < 0.35 { 2 } else { 1 };
            let kinds = shown.kinds.iter().cycle().skip(first);
            for (number, kind) in (0..).zip(kinds.take(count.min(shown.kinds.len()))) {
                let is_first = (had.iter())
                    .all(|(other, at)| other != kind || far_m(*at, here) > SAME_APART_M);
                if is_first && self.show(*kind, here, (seed, number)) {
                    had.push((*kind, here));
                }
            }
        }
    }

    /// Stands a thing between a place and its street, with its front to the street.
    fn show(&mut self, kind: OutdoorKind, here: Plan, (seed, number): (u64, u64)) -> bool {
        let far = WITHIN_M + 12.0;
        let wide = ((here.0 - far, here.0 + far), (here.1 - far, here.1 + far));
        let there = self.in_the_way(wide);
        let taken = self.taken_in(wide);
        let fences = self.barriers_in(wide);
        let reach = reach_m(FittingKind::Outdoor(kind));
        let spot = (0..TRIES).find_map(|attempt| {
            let draw = |salt: u64| chance(seed, (number * TRIES + attempt) * 2 + salt + 3);
            let out_m = WITHIN_M * draw(0).sqrt();
            let (sin, cos) = (draw(1) * std::f64::consts::TAU).sin_cos();
            let at = (here.0 + sin * out_m, here.1 + cos * out_m);
            let (edge_m, foot) = there.nearest_street(at)?;
            let place = self.metric.position(at);
            let is_free = edge_m < reach + BY_THE_STREET_M
                && there.is_in_sight(at, foot)
                && (fences.iter()).all(|(a, b)| to_stretch(at, *a, *b).0 > reach + FENCES_M)
                && self.within(place)
                && (taken.iter()).all(|(other, m)| far_m(*other, at) > reach + m + 0.4)
                && there.is_clear(at, reach, OFF_M)
                && !self.on_pier(place)
                && !self.is_on_a_ground(place)
                && !self.is_on_water(place);
            is_free.then(|| (at, (foot.0 - at.0).atan2(foot.1 - at.1)))
        });
        if let Some((at, heading_rad)) = spot {
            self.stand(kind, at, heading_rad);
        }
        spot.is_some()
    }

    /// Lays a row of stars in the pavement of the street nearest to a place.
    fn lay_stars(&mut self, here: Plan) -> bool {
        let far = WITHIN_M + 20.0;
        let wide = ((here.0 - far, here.0 + far), (here.1 - far, here.1 + far));
        let there = self.in_the_way(wide);
        let Some((edge_m, foot)) = there.nearest_street(here).filter(|it| it.0 < WITHIN_M) else {
            return false;
        };
        let all_m = far_m(here, foot).max(1e-6);
        let out = ((here.0 - foot.0) / all_m, (here.1 - foot.1) / all_m);
        let along = (out.1, -out.0);
        let off_m = all_m - edge_m + STARS_OFF_EDGE_M;
        let taken = self.taken_in(wide);
        let mut has_any = false;
        for number in 0..STARS {
            let along_m = (f64::from(number) - f64::from(STARS - 1) * 0.5) * STARS_APART_M;
            let at = (
                foot.0 + out.0 * off_m + along.0 * along_m,
                foot.1 + out.1 * off_m + along.1 * along_m,
            );
            let place: Position = self.metric.position(at);
            let is_free = self.within(place)
                && there.is_clear(at, 0.5, (-9.0, 0.4, 0.3))
                && (taken.iter()).all(|(other, m)| far_m(*other, at) > m + 0.4)
                && !self.is_on_a_ground(place);
            if is_free {
                self.stand(
                    OutdoorKind::StarInThePavement,
                    at,
                    out.0.atan2(out.1) + FRAC_PI_2 * 2.0,
                );
                has_any = true;
            }
        }
        has_any
    }
}

fn far_m(a: Plan, b: Plan) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::at;
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use ow_geo::GeoRect;

    fn wkb(ends: &[Position], is_line: bool) -> Value {
        let mut bytes = vec![1, if is_line { 2 } else { 1 }, 0, 0, 0];
        if is_line {
            bytes.extend((ends.len() as u32).to_le_bytes());
        }
        for end in ends {
            bytes.extend(end.0.to_le_bytes());
            bytes.extend(end.1.to_le_bytes());
        }
        Value::Bytes(bytes)
    }

    fn place(category: &str, east_m: f64) -> Row {
        let primary = Value::Text(category.to_owned());
        vec![
            ("geometry".to_owned(), wkb(&[at(east_m, 12.0)], false)),
            (
                "categories".to_owned(),
                Value::Record(vec![("primary".to_owned(), primary)]),
            ),
        ]
    }

    #[test]
    fn a_motel_has_its_sign_by_the_street_and_a_cinema_stars_in_the_pavement() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let text = |value: &str| Value::Text(value.to_owned());
        city.add_segments(&[vec![
            (
                "geometry".to_owned(),
                wkb(&[at(-500.0, 0.0), at(500.0, 0.0)], true),
            ),
            ("subtype".to_owned(), text("road")),
            ("class".to_owned(), text("residential")),
        ]]);
        let places = [
            place("motel", -200.0),
            place("motel", -190.0),
            place("cinema", 200.0),
            place("dentist", 0.0),
        ];
        city.add_place_signs(&places);
        let count = |kind: OutdoorKind| {
            let same = |thing: &&ow_built::Standing| thing.kind == FittingKind::Outdoor(kind);
            city.standing.iter().filter(same).count()
        };
        assert_eq!(count(OutdoorKind::MotelSign), 1, "{:?}", city.standing);
        assert_eq!(count(OutdoorKind::StarInThePavement), usize::from(STARS));
        let street = city.metric.metres(at(0.0, 0.0)).1;
        for thing in &city.standing {
            let here = (thing.point.longitude_deg, thing.point.latitude_deg);
            let here = city.metric.metres(here);
            assert!((here.1 - street).abs() > 3.0, "{thing:?}");
            if thing.kind == FittingKind::Outdoor(OutdoorKind::MotelSign) {
                let way = thing.heading_rad.unwrap_or(0.0);
                assert!(way.cos() * (street - here.1) > 0.0, "{thing:?}");
            }
        }
    }
}
