//! Which buildings people walk into to do something there: offices, clinics, churches and the
//! like, from what the map says stands in a building or what the building itself is for.

use super::{City, GeoPoint, Position, Row, point, text};
use ow_built::{Building, DOOR_HEIGHT_M, Hall, hall_places, signed_area_m2};

/// The classes of buildings in the source that are halls whoever is in them.
const CLASSES: [(Hall, &[&str]); 7] = [
    // The rooms of other faiths look otherwise, so their buildings stay shut.
    (Hall::Church, &["church", "chapel", "cathedral"]),
    (Hall::Library, &["library"]),
    (Hall::Clinic, &["hospital", "clinic"]),
    (Hall::Gallery, &["museum"]),
    (Hall::Hotel, &["hotel"]),
    (
        Hall::School,
        &["school", "college", "university", "kindergarten"],
    ),
    (Hall::Office, &["office", "government"]),
];
/// The classes of buildings that people live in, where nobody else walks in.
const HOMES: [&str; 13] = [
    "house",
    "detached",
    "semidetached_house",
    "bungalow",
    "residential",
    "apartments",
    "dormitory",
    "terrace",
    "static_caravan",
    "garage",
    "garages",
    "carport",
    "shed",
];

/// The categories of places that make the building they are in a hall, in the order in which
/// they claim one that has several.
const CATEGORIES: [(Hall, &[&str]); 10] = [
    (Hall::Church, &["church_cathedral"]),
    (Hall::Library, &["library"]),
    (Hall::Gallery, &["art_gallery", "museum", "art_museum"]),
    (
        Hall::Clinic,
        &[
            "hospital",
            "medical_center",
            "doctor",
            "dentist",
            "urgent_care_clinic",
            "pediatrician",
            "dermatologist",
            "internal_medicine",
            "family_practice",
            "obstetrician_and_gynecologist",
            "physical_therapy",
            "chiropractor",
            "optometrist",
            "cosmetic_dentist",
            "plastic_surgeon",
            "health_and_medical",
            "veterinarian",
        ],
    ),
    (
        Hall::Gym,
        &[
            "gym",
            "yoga_studio",
            "pilates_studio",
            "martial_arts_club",
            "dance_school",
            "fitness_trainer",
        ],
    ),
    (Hall::Hotel, &["hotel", "resort", "motel", "inn", "hostel"]),
    (Hall::Bank, &["bank_credit_union", "banks", "credit_union"]),
    (
        Hall::School,
        &[
            "elementary_school",
            "middle_school",
            "high_school",
            "school",
            "private_school",
            "public_school",
            "preschool",
            "language_school",
            "tutoring_center",
            "college_university",
            "education",
        ],
    ),
    (
        Hall::Salon,
        &[
            "hair_salon",
            "barber",
            "beauty_salon",
            "beauty_and_spa",
            "nail_salon",
        ],
    ),
    (
        Hall::Office,
        &[
            "accountant",
            "advertising_agency",
            "architectural_designer",
            "business_management_services",
            "central_government_office",
            "commercial_real_estate",
            "corporate_office",
            "employment_agencies",
            "engineering_services",
            "financial_advising",
            "financial_service",
            "graphic_designer",
            "information_technology_company",
            "insurance_agency",
            "interior_design",
            "lawyer",
            "legal_services",
            "media_news_company",
            "mortgage_broker",
            "movie_television_studio",
            "public_and_government_association",
            "public_service_and_government",
            "real_estate",
            "real_estate_agent",
            "social_service_organizations",
            "software_development",
            "telecommunications_company",
            "travel_services",
            "web_designer",
        ],
    ),
];

/// The smallest building with a hall, in square metres, and the lowest walls of one, in metres.
pub(super) const SMALLEST_M2: f64 = 90.0;
pub(super) const LOWEST_WALL_M: f32 = 3.6;
/// How far from the walls of a building a place may be that is in it, in metres. Shops may be
/// farther: of them there is one to each building at least.
pub(super) const REACH_M: f64 = 4.0;
/// From where to where along its wall the door is, as shares: its rooms go as far to either
/// side of it.
pub(super) const DOOR_ALONG: (f64, f64) = (0.4, 0.6);
/// The least floor that is worth walking into, in square metres.
const LEAST_FLOOR_M2: usize = 45;
/// The most the floor is over the ground at the door, in metres, as for a shop.
const RISES_M: f32 = super::SHOP_RISES_M;
/// How much wall there is over the door at least, in metres.
const OVER_DOOR_M: f32 = 0.9;

/// What hall a category of places is, with its rank: the lowest claims a building first.
pub(super) fn of_category(category: &str) -> Option<(usize, Hall)> {
    let mut all = CATEGORIES.iter().enumerate();
    all.find(|(_, (_, names))| names.contains(&category))
        .map(|(rank, (hall, _))| (rank, *hall))
}

/// What hall a building of the source is by itself.
pub(super) fn of_building(row: &Row) -> Option<Hall> {
    let class = text(row, "class")?;
    let named = CLASSES.iter().find(|(_, names)| names.contains(&class));
    named.map(|(hall, _)| *hall)
}

/// Whether the source says that people live in a building.
pub(super) fn is_home(row: &Row) -> bool {
    text(row, "class").is_some_and(|class| HOMES.contains(&class))
}

/// The largest rooms a hall has, as a size.
fn most_size(hall: Hall) -> u8 {
    match hall {
        Hall::Church => 7,
        Hall::Library => 5,
        Hall::Gallery | Hall::Gym => 4,
        Hall::Office | Hall::Bank | Hall::Clinic | Hall::Hotel => 3,
        Hall::School => 2,
        Hall::Salon => 1,
    }
}

impl City<'_> {
    /// The size of the rooms of a hall whose door is at `at` in the wall from one corner of its
    /// building to the next, and how high their floor is: over all the ground under them, and
    /// not too many steps up from the street. `None` where no room fits.
    pub(super) fn hall_room(
        &self,
        hall: Hall,
        building: &Building,
        wall: (GeoPoint, GeoPoint),
        at: Position,
    ) -> Option<(u8, f32)> {
        let door_m = self.standing_m(at).max(building.base_m);
        let metres = |corner: &GeoPoint| {
            self.metric
                .metres((corner.longitude_deg, corner.latitude_deg))
        };
        let (from, to) = (metres(&wall.0), metres(&wall.1));
        let corners: Vec<(f64, f64)> = building.footprint.iter().map(metres).collect();
        let side = signed_area_m2(&corners).signum();
        let inward = ((from.1 - to.1) * side, (to.0 - from.0) * side);
        let inward_rad = inward.0.atan2(inward.1);
        let under_roof_m = building.base_m + building.height_m - DOOR_HEIGHT_M as f32 - OVER_DOOR_M;
        let mut found: Option<(u8, f32, usize)> = None;
        for size in 0..=most_size(hall) {
            let places = hall_places(building, point(at), inward_rad, size);
            // One of the next size that has no more floor is the same room.
            if found.is_some_and(|(_, _, floor)| places.len() <= floor) {
                break;
            }
            let floor_m = places
                .iter()
                .map(|place| self.standing_m((place.longitude_deg, place.latitude_deg)))
                .fold(door_m, f32::max);
            if floor_m > (door_m + RISES_M).min(under_roof_m) {
                break;
            }
            if places.len() >= LEAST_FLOOR_M2 {
                found = Some((size, floor_m, places.len()));
            }
        }
        found.map(|(size, floor_m, _)| (size, floor_m))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_makes_its_building_what_it_is_and_the_rarer_comes_first() {
        let (church, hall) = of_category("church_cathedral").unwrap();
        assert_eq!(hall, Hall::Church);
        let (office, hall) = of_category("lawyer").unwrap();
        assert_eq!(hall, Hall::Office);
        assert!(church < office);
        assert_eq!(of_category("coffee_shop"), None);
        assert_eq!(of_category("parking"), None);
    }

    #[test]
    fn nothing_that_sells_goods_is_a_hall() {
        for (_, names) in CATEGORIES {
            for name in names {
                assert_eq!(ow_economy::ShopKind::from_category(name), None, "{name}");
            }
        }
    }
}
