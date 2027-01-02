//! In which style each building is, and what that says of its roof and its paint.
//!
//! The source says how high a building is and seldom how it looks. The region file says how
//! often each style is met in a neighbourhood, and here each building draws one from that. What
//! the source does say wins: nothing with a pitched roof is of today, and a roof that looks red
//! from above is likely one of clay tiles.

use super::{City, Position, Row, chance, purposes, text};
use crate::region::StyleMix;
use ow_built::{Purpose, Roof, Style};

/// Buildings on less ground than this, in square metres, and higher than this, in metres, are in
/// no style: sheds and towers.
const LEAST_M2: f64 = 34.0;
const MOST_M: f32 = 32.0;
/// How much redder than blue a roof looks from above that is likely of clay, of 255, and how
/// much more likely a Spanish building is there, and how much less elsewhere.
const RED_FROM: f32 = 30.0;
const SPANISH_WHERE_RED: f64 = 3.5;
const SPANISH_ELSEWHERE: f64 = 0.7;

/// What the source does not say of a building, as its style has it.
pub(super) struct Habit {
    /// The share with a pitched roof, and of those the share that is gabled.
    pitched: f64,
    gabled: f64,
    /// How far the roof rises for each metre that the house is wide.
    pub(super) steep: f32,
    /// How high such a building is at most, in metres.
    most_m: f32,
    walls: &'static [[u8; 3]],
    roofs: &'static [[u8; 3]],
}

const CLAY: &[[u8; 3]] = &[
    [178, 100, 74],
    [166, 92, 68],
    [188, 116, 86],
    [154, 88, 70],
    [172, 108, 82],
];
const DARK_SHINGLES: &[[u8; 3]] = &[[92, 92, 94], [112, 108, 104], [78, 80, 86], [104, 94, 86]];

const SPANISH: Habit = Habit {
    pitched: 0.78,
    gabled: 0.45,
    steep: 0.2,
    most_m: MOST_M,
    walls: &[
        [244, 240, 230],
        [240, 232, 214],
        [236, 222, 196],
        [246, 244, 238],
        [232, 208, 178],
        [226, 192, 160],
    ],
    roofs: CLAY,
};
const CRAFTSMAN: Habit = Habit {
    pitched: 1.0,
    gabled: 0.9,
    steep: 0.22,
    most_m: 10.0,
    walls: &[
        [112, 122, 96],
        [134, 110, 84],
        [92, 104, 110],
        [150, 134, 106],
        [122, 86, 66],
        [168, 160, 130],
    ],
    roofs: &[[98, 88, 78], [84, 82, 80], [112, 98, 84]],
};
const RANCH: Habit = Habit {
    pitched: 1.0,
    gabled: 0.4,
    steep: 0.17,
    most_m: 6.5,
    walls: &[
        [232, 226, 210],
        [206, 196, 172],
        [188, 196, 186],
        [222, 208, 182],
        [176, 160, 138],
        [214, 220, 218],
    ],
    roofs: &[
        [150, 140, 126],
        [120, 112, 102],
        [168, 160, 150],
        [106, 98, 90],
    ],
};
const COTTAGE: Habit = Habit {
    pitched: 1.0,
    gabled: 0.8,
    steep: 0.33,
    most_m: 8.5,
    walls: &[
        [176, 200, 208],
        [226, 214, 158],
        [190, 208, 180],
        [232, 196, 180],
        [152, 172, 188],
        [240, 238, 230],
        [168, 158, 146],
    ],
    roofs: &[[128, 124, 118], [104, 102, 102], [146, 134, 120]],
};
const TRADITIONAL: Habit = Habit {
    pitched: 1.0,
    gabled: 0.75,
    steep: 0.4,
    most_m: MOST_M,
    walls: &[
        [246, 245, 241],
        [240, 238, 232],
        [212, 216, 218],
        [226, 220, 204],
        [148, 160, 172],
    ],
    roofs: DARK_SHINGLES,
};
const CONTEMPORARY: Habit = Habit {
    pitched: 0.0,
    gabled: 0.0,
    steep: 0.2,
    most_m: MOST_M,
    walls: &[
        [244, 244, 242],
        [236, 236, 234],
        [198, 196, 192],
        [96, 98, 102],
        [218, 212, 202],
        [140, 134, 128],
    ],
    roofs: &[[190, 188, 184], [160, 158, 154], [206, 204, 200]],
};
const DECO: Habit = Habit {
    pitched: 0.0,
    gabled: 0.0,
    steep: 0.2,
    most_m: MOST_M,
    walls: &[
        [240, 232, 214],
        [206, 226, 216],
        [240, 210, 196],
        [244, 242, 236],
        [226, 218, 172],
        [198, 214, 224],
    ],
    roofs: &[[176, 172, 164], [150, 148, 144]],
};
const MID_CENTURY: Habit = Habit {
    pitched: 0.0,
    gabled: 0.0,
    steep: 0.2,
    most_m: MOST_M,
    walls: &[
        [232, 226, 208],
        [206, 214, 198],
        [230, 204, 176],
        [196, 210, 214],
        [240, 236, 226],
        [214, 188, 150],
        [186, 176, 160],
    ],
    roofs: &[[196, 192, 184], [172, 168, 160], [150, 146, 140]],
};

/// What buildings of a style are like, or `None` for a plain one.
pub(super) fn habit(style: Style) -> Option<&'static Habit> {
    match style {
        Style::Plain => None,
        Style::Spanish => Some(&SPANISH),
        Style::Craftsman => Some(&CRAFTSMAN),
        Style::Ranch => Some(&RANCH),
        Style::Cottage => Some(&COTTAGE),
        Style::Traditional => Some(&TRADITIONAL),
        Style::Contemporary => Some(&CONTEMPORARY),
        Style::Deco => Some(&DECO),
        Style::MidCentury => Some(&MID_CENTURY),
    }
}

/// One of some paints, by a number from 0 to 1.
fn one_of(paints: &[[u8; 3]], draw: f64) -> Option<[u8; 3]> {
    paints.get((draw * paints.len() as f64) as usize).copied()
}

impl Habit {
    /// The shape of its roof, if the outline allows a pitched one.
    pub(super) fn roof(&self, seed: u64, may_be_pitched: bool) -> Roof {
        if !may_be_pitched || chance(seed, 2) >= self.pitched {
            Roof::Flat
        } else if chance(seed, 12) < self.gabled {
            Roof::Gabled
        } else {
            Roof::Hipped
        }
    }

    pub(super) fn wall_color(&self, seed: u64) -> Option<[u8; 3]> {
        one_of(self.walls, chance(seed, 3))
    }

    pub(super) fn roof_color(&self, seed: u64) -> Option<[u8; 3]> {
        one_of(self.roofs, chance(seed, 4))
    }
}

/// What is known of a building when its style is drawn.
pub(super) struct Known {
    pub(super) middle: Position,
    pub(super) seed: u64,
    pub(super) area_m2: f64,
    pub(super) high_m: f32,
    pub(super) is_house: bool,
    /// Whether its roof is flat, if that was measured.
    pub(super) is_flat: Option<bool>,
    /// What its roof looks like from above, as sRGB.
    pub(super) seen: Option<[f32; 3]>,
}

impl City<'_> {
    /// Gives the buildings to come styles as the region says.
    pub fn build_in(&mut self, styles: &[StyleMix]) {
        self.styles = styles.to_vec();
    }

    /// The style of a building.
    pub(super) fn style_of(&self, row: &Row, known: &Known) -> Style {
        let purpose = purposes::purpose_of(row);
        let is_of_its_own = !matches!(purpose, Purpose::Other | Purpose::Flats | Purpose::House)
            || purposes::is_mobile_home(row);
        if is_of_its_own || known.area_m2 < LEAST_M2 || known.high_m > MOST_M {
            return Style::Plain;
        }
        let here = |mix: &&StyleMix| {
            let (east, north) = (known.middle.0.to_radians(), known.middle.1.to_radians());
            mix.of_houses == known.is_house
                && mix.within.is_none_or(|area| area.contains(north, east))
        };
        let Some(mix) = self.styles.iter().find(here) else {
            return Style::Plain;
        };
        // What the source says of the roof rules out what has another.
        let is_flat = text(row, "roof_shape").map(|shape| shape == "flat");
        let is_flat = is_flat.or(known.is_flat);
        let is_red = known.seen.map(|[red, _, blue]| red - blue >= RED_FROM);
        let share = |(style, share): &(Style, f64)| {
            let fits = match (is_flat, habit(*style)) {
                (Some(true), Some(habit)) => habit.pitched < 1.0,
                (Some(false), Some(habit)) => habit.pitched > 0.0,
                _ => true,
            };
            let fits = fits && habit(*style).is_none_or(|habit| known.high_m <= habit.most_m);
            let likely = match (style, is_red) {
                (Style::Spanish, Some(true)) => SPANISH_WHERE_RED,
                (Style::Spanish, Some(false)) => SPANISH_ELSEWHERE,
                _ => 1.0,
            };
            if fits { share * likely } else { 0.0 }
        };
        let all: f64 = mix.shares.iter().map(share).sum();
        let mut left = chance(known.seed, 11) * all;
        for one in &mix.shares {
            left -= share(one);
            if left < 0.0 {
                return one.0;
            }
        }
        Style::Plain
    }
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::square;
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    fn mix(of_houses: bool, within: Option<GeoRect>, shares: &[(Style, f64)]) -> StyleMix {
        StyleMix {
            of_houses,
            within,
            shares: shares.to_vec(),
        }
    }

    /// Sixty houses in a row from west to east, `high_m` metres high and `roof` over them, in a
    /// region with some styles.
    fn houses(styles: &[StyleMix], high_m: f64, roof: Option<&str>) -> Vec<(Style, Roof, f64)> {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.build_in(styles);
        let rows: Vec<Row> = (0..60)
            .map(|number| {
                let mut row = square("house", (f64::from(number) * 28.0 - 860.0, 0.0), 6.0);
                row.push(("height".to_owned(), Value::Float(high_m)));
                row.extend(
                    roof.map(|shape| ("roof_shape".to_owned(), Value::Text(shape.to_owned()))),
                );
                row
            })
            .collect();
        city.add_buildings(&rows);
        let found = city.buildings.iter();
        found
            .map(|sited| (sited.building.style, sited.building.roof, sited.centre.0))
            .collect()
    }

    fn count(found: &[(Style, Roof, f64)], style: Style) -> usize {
        found.iter().filter(|(own, ..)| *own == style).count()
    }

    #[test]
    fn houses_are_in_the_styles_of_their_neighbourhood_by_their_shares() {
        let border_deg = houses(&[], 5.0, None)[40].2;
        let east = GeoRect::from_degrees(border_deg, 34.04, -118.47, 34.06);
        let styles = [
            mix(false, None, &[(Style::Deco, 1.0)]),
            mix(true, Some(east), &[(Style::Craftsman, 1.0)]),
            mix(true, None, &[(Style::Spanish, 2.0), (Style::Ranch, 1.0)]),
        ];
        let found = houses(&styles, 5.0, None);
        assert_eq!(found.len(), 60);
        for (style, _, longitude_deg) in &found {
            assert_eq!(*style == Style::Craftsman, *longitude_deg >= border_deg);
        }
        assert_eq!(count(&found, Style::Deco), 0);
        assert!(count(&found, Style::Spanish) > 10);
        assert!(count(&found, Style::Ranch) > 4);
        assert_eq!(found, houses(&styles, 5.0, None));
        // A region that says nothing has plain ones.
        assert_eq!(count(&houses(&[], 5.0, None), Style::Plain), 60);
    }

    #[test]
    fn what_the_map_says_of_a_roof_and_its_height_rules_styles_out() {
        let both = [mix(
            true,
            None,
            &[(Style::Contemporary, 1.0), (Style::Ranch, 1.0)],
        )];
        let gabled = houses(&both, 5.0, Some("gabled"));
        assert_eq!(count(&gabled, Style::Ranch), 60);
        assert!(gabled.iter().all(|(_, roof, _)| *roof == Roof::Gabled));
        let flat = houses(&both, 5.0, Some("flat"));
        assert_eq!(count(&flat, Style::Contemporary), 60);
        assert!(flat.iter().all(|(_, roof, _)| *roof == Roof::Flat));
        // A ranch house has one storey.
        let high = houses(&both, 9.0, None);
        assert_eq!(count(&high, Style::Contemporary), 60);
        let either = houses(&both, 5.0, None);
        assert!(count(&either, Style::Ranch) > 15 && count(&either, Style::Contemporary) > 15);
    }

    #[test]
    fn each_style_can_be_built_as_it_says() {
        for style in Style::ALL {
            let Some(habit) = habit(style) else {
                assert_eq!(style, Style::Plain);
                continue;
            };
            assert!(!habit.walls.is_empty() && !habit.roofs.is_empty());
            let found = houses(&[mix(true, None, &[(style, 1.0)])], 5.0, None);
            assert_eq!(count(&found, style), 60, "{style:?}");
            let pitched = found.iter().filter(|(_, roof, _)| *roof != Roof::Flat);
            let share = pitched.count() as f64 / 60.0;
            assert!((share - habit.pitched).abs() < 0.2, "{style:?} {share}");
        }
    }
}
