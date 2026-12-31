//! Which buildings people walk into to do something there: offices, clinics, churches and the
//! like, from what the map says stands in a building or what the building itself is for.

use super::{City, GeoPoint, Position, Row, Shopfront, point, text};
use crate::region::FireStation;
use ow_built::{
    BAYS_ASIDE_M, BAYS_HIGH_M, Building, BuiltTile, DOOR_HEIGHT_M, Hall, Place, hall_places,
    signed_area_m2, station_bays,
};
use ow_geo::TileId;

/// The classes of buildings in the source that are halls whoever is in them.
const CLASSES: [(Hall, &[&str]); 8] = [
    (Hall::FireStation, &["fire_station"]),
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

/// How much farther from the ends of its wall the door of a fire station is than its bays need, in
/// metres: places on the map are rounded.
const SPARE_M: f64 = 0.05;
/// How far from its building the place of a fire station may be, and how near another counts as
/// the same station told of twice, in metres.
pub(super) const FIRE_REACH_M: f64 = 12.0;
pub(super) const SAME_STATION_M: f64 = 60.0;
/// How much wall there is over the doors of the bays at least, for the name of the station, in
/// metres.
const OVER_BAYS_M: f32 = 1.0;
/// How much farther from a street than the nearest wall one with room for bays may be, in
/// metres.
const FARTHER_M: f64 = 30.0;
/// How far out from the wall and to either side of the door nothing is planted before a fire
/// station, in metres.
const APRON_M: (f64, f64) = (16.0, 8.0);

/// From where to where along a wall of a length in metres the door of a fire station goes, as
/// shares: it has a bay on each side of it. `None` where these do not fit.
pub(super) fn fire_door_along(wall_m: f64) -> Option<(f64, f64)> {
    let aside = (BAYS_ASIDE_M + SPARE_M) / wall_m;
    (aside <= 0.5).then(|| (aside.max(DOOR_ALONG.0), (1.0 - aside).min(DOOR_ALONG.1)))
}

/// Whether there is room for bays in a building with such a front.
fn has_bays(building: Building, front: &Shopfront) -> bool {
    let Some(corner) = building.footprint.first() else {
        return false;
    };
    let (latitude_rad, longitude_rad) = (
        corner.latitude_deg.to_radians(),
        corner.longitude_deg.to_radians(),
    );
    let id = TileId::containing(super::FINEST_LEVEL, latitude_rad, longitude_rad);
    let mut tile = BuiltTile::empty(id);
    tile.buildings.push(building);
    tile.places.push(Place {
        building: 0,
        edge: front.edge,
        along: front.along,
        floor_m: front.floor_m,
        kind: front.kind,
        seed: front.seed,
    });
    station_bays(&tile, 0, &|_| 0).is_some()
}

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
        Hall::Office | Hall::Bank | Hall::Clinic | Hall::Hotel | Hall::FireStation => 3,
        Hall::School => 2,
        Hall::Salon => 1,
    }
}

impl City<'_> {
    /// Has the fire stations be where a region says. Call before the places are added.
    pub fn call_out_from(&mut self, stations: &[FireStation]) {
        self.fire_stations = stations.to_vec();
    }

    /// The front of the fire station in a building: the wall nearest a street that has room for
    /// two bays. `walls` are those that may be it, each with how far it is from a street in
    /// metres, its number, and from where to where along it the door may be. With it comes how
    /// high the walls have to be, in metres: the source has some lower than an engine is. `None`
    /// where the station is too small for people to walk into.
    pub(super) fn fire_front(
        &self,
        index: usize,
        mut walls: Vec<(f64, u16, [f64; 2])>,
        seed: u32,
    ) -> Option<(Shopfront, f32)> {
        walls.sort_by(|a, b| a.0.total_cmp(&b.0));
        let nearest_m = walls.first()?.0;
        walls.retain(|wall| wall.0 < nearest_m + FARTHER_M);
        let sited = self.buildings.get(index)?;
        let corners = &sited.building.footprint;
        let mut without_bays = None;
        for (_, edge, [first, last]) in walls {
            let a = *corners.get(usize::from(edge))?;
            let b = *corners.get((usize::from(edge) + 1) % corners.len())?;
            for along in [f64::midpoint(first, last), first, last] {
                let at = (
                    a.longitude_deg + (b.longitude_deg - a.longitude_deg) * along,
                    a.latitude_deg + (b.latitude_deg - a.latitude_deg) * along,
                );
                let mut building = sited.building.clone();
                let highest_floor_m = self.standing_m(at).max(building.base_m) + RISES_M;
                let need_m = highest_floor_m - building.base_m + BAYS_HIGH_M as f32 + OVER_BAYS_M;
                building.height_m = building.height_m.max(need_m);
                let high_m = building.height_m;
                let hall = Hall::FireStation;
                let Some((size, floor_m)) = self.hall_room(hall, &building, (a, b), at) else {
                    continue;
                };
                let front = Shopfront {
                    building: index,
                    edge,
                    along: along as f32,
                    floor_m,
                    kind: hall.kind(size),
                    seed,
                };
                if has_bays(building, &front) {
                    return Some((front, high_m));
                }
                without_bays = without_bays.or(Some((front, sited.building.height_m)));
            }
        }
        without_bays
    }

    /// The corners of the ground before the bays of each fire station, which engines drive
    /// over.
    pub(super) fn aprons(&self) -> Vec<Vec<Position>> {
        let fronts = self.shopfronts.iter();
        let stations = fronts.filter(|front| Hall::of_kind(front.kind) == Some(Hall::FireStation));
        let aprons = stations.filter_map(|front| {
            let footprint = &self.buildings.get(front.building)?.building.footprint;
            let metres = |corner: &GeoPoint| {
                self.metric
                    .metres((corner.longitude_deg, corner.latitude_deg))
            };
            let corners: Vec<(f64, f64)> = footprint.iter().map(metres).collect();
            let from = *corners.get(usize::from(front.edge))?;
            let to = *corners.get((usize::from(front.edge) + 1) % corners.len())?;
            let long_m = (to.0 - from.0).hypot(to.1 - from.1);
            let way = ((to.0 - from.0) / long_m, (to.1 - from.1) / long_m);
            let side = signed_area_m2(&corners).signum();
            let out = (way.1 * side, -way.0 * side);
            let door_m = long_m * f64::from(front.along);
            let (out_m, aside_m) = APRON_M;
            let at = |along_m: f64, by_m: f64| {
                let east_m = from.0 + way.0 * along_m + out.0 * by_m;
                let north_m = from.1 + way.1 * along_m + out.1 * by_m;
                self.metric.position((east_m, north_m))
            };
            Some(vec![
                at(door_m - aside_m, 0.0),
                at(door_m + aside_m, 0.0),
                at(door_m + aside_m, out_m),
                at(door_m - aside_m, out_m),
            ])
        });
        aprons.collect()
    }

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
    fn a_fire_station_needs_a_wall_for_two_bays() {
        assert_eq!(fire_door_along(9.0), None);
        let (from, to) = fire_door_along(12.0).unwrap();
        assert!(from > 0.45 && to < 0.55 && from <= to);
        assert_eq!(fire_door_along(40.0), Some(DOOR_ALONG));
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
