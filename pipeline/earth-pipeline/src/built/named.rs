//! Which buildings are shown with their name: those the public knows a place by, and neither
//! businesses nor anybody's home.

use super::{City, Row, text};

/// The kinds of buildings that are everybody's, as the source has them.
const PUBLIC_KINDS: [&str; 3] = ["civic", "education", "religious"];
/// Words in the names of businesses that the source counts among those.
const PRIVATE_WORDS: [&str; 4] = ["Animal", "Pet ", "Veterinary", "VCA"];

impl City<'_> {
    /// Has buildings whose names have one of these in them be shown with it, whatever they are.
    /// Call before the buildings are added.
    pub fn name_in_public(&mut self, names: &[String]) {
        self.public_names = names.to_vec();
    }

    /// Whether a building is shown with its name.
    pub(super) fn is_told(&self, row: &Row, name: &str) -> bool {
        let is_public = text(row, "subtype").is_some_and(|kind| PUBLIC_KINDS.contains(&kind))
            && !PRIVATE_WORDS.iter().any(|word| name.contains(word));
        is_public || (self.public_names.iter()).any(|known| name.contains(known.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    #[test]
    fn a_town_hall_and_what_a_region_names_are_told_and_a_shop_and_a_home_are_not() {
        let scene = Mosaic::new(Vec::new());
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let mut city = City::new(bounds, &Cutting, &scene);
        let of = |kind: &str| vec![("subtype".to_owned(), Value::Text(kind.to_owned()))];
        assert!(city.is_told(&of("civic"), "City Hall"));
        assert!(!city.is_told(&of("civic"), "Seaside Animal Hospital"));
        assert!(!city.is_told(&of("commercial"), "Grand Hotel"));
        assert!(!city.is_told(&of("residential"), "Smith House"));
        assert!(!city.is_told(&Vec::new(), "Old Mill"));
        city.name_in_public(&["Mill".to_owned()]);
        assert!(city.is_told(&Vec::new(), "Old Mill"));
    }
}
