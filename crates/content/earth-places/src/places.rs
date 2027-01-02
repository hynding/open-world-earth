//! Named views of the first region, and the tour through them.

use ow_assembly::WheelShape;
use ow_geo::{Geodetic, LocalFrame};
use ow_math::DVec3;
use ow_runtime::PlacedWheel;
use ow_runtime::earth::{CameraPose, EelgrassBed, Newcomers, Outing, ShowSite, Tour, TourStop};
use ow_runtime::play::sound::FixedSound;
use ow_runtime::play::{
    COURT_KEPT_CLEAR_M, CabStop, PlacedChessTable, PlacedCourt, PlacedRings, PlacedTelescope,
    Refuge, RescueStations, Stable, Yard, YardKind,
};
use ow_runtime::{AirRoute, AirSort};
use ow_runtime::{SeaRoute, SeaSort};
use ow_sound::Recipe;
use std::f64::consts::FRAC_PI_2;

/// A named place to look from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// The name used on the command line and in the page address.
    pub name: &'static str,
    /// What the view shows.
    pub description: &'static str,
    /// Latitude in degrees north.
    pub latitude_deg: f64,
    /// Longitude in degrees east.
    pub longitude_deg: f64,
    /// Height above the ellipsoid in metres.
    pub height_m: f64,
    /// Compass heading in degrees clockwise from north.
    pub heading_deg: f64,
    /// Pitch in degrees above the horizon; negative looks down.
    pub pitch_deg: f64,
    /// How long the tour takes to arrive here from the stop before, in seconds.
    pub travel_seconds: f64,
}

impl Place {
    /// The camera pose for this place.
    pub fn pose(&self) -> CameraPose {
        CameraPose::from_degrees(
            self.latitude_deg,
            self.longitude_deg,
            self.height_m,
            self.heading_deg,
            self.pitch_deg,
        )
    }
}

/// A named place to start playing from, on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Start {
    /// The name used on the command line and in the page address.
    pub name: &'static str,
    /// What is there.
    pub description: &'static str,
    /// Latitude in degrees north.
    pub latitude_deg: f64,
    /// Longitude in degrees east.
    pub longitude_deg: f64,
    /// The compass direction faced, in degrees clockwise from north.
    pub heading_deg: f64,
    /// About how high the deck stood on is, in metres above the
    /// ellipsoid, where the start is not on the ground.
    pub deck_m: Option<f64>,
}

/// The named starts.
pub const STARTS: &[Start] = &[
    Start {
        name: "street",
        description: "Wilshire Boulevard in Santa Monica, facing inland along it",
        latitude_deg: 34.01835,
        longitude_deg: -118.49927,
        heading_deg: 45.0,
        deck_m: None,
    },
    Start {
        name: "beach",
        description: "the sand north of Santa Monica Pier, facing the sea",
        latitude_deg: 34.01000,
        longitude_deg: -118.49830,
        heading_deg: 225.0,
        deck_m: None,
    },
    Start {
        name: "wheel",
        description: "on Santa Monica Pier, at the foot of the Pacific Wheel",
        latitude_deg: 34.00822,
        longitude_deg: -118.49803,
        heading_deg: 90.0,
        deck_m: Some(PIER_DECK_M),
    },
    Start {
        name: "coaster",
        description: "on Santa Monica Pier, at the foot of the steps to the roller coaster",
        latitude_deg: 34.008_298,
        longitude_deg: -118.497_518,
        heading_deg: 47.0,
        deck_m: Some(PIER_DECK_M),
    },
    Start {
        name: "drop-tower",
        description: "on Santa Monica Pier, before the drop tower beside the Pacific Wheel",
        latitude_deg: 34.008_116,
        longitude_deg: -118.497_980,
        heading_deg: 99.0,
        deck_m: Some(PIER_DECK_M),
    },
    Start {
        name: "stalls",
        description: "on Santa Monica Pier, before the stalls where things are thrown for prizes",
        latitude_deg: 34.009_237,
        longitude_deg: -118.497_199,
        heading_deg: 224.4,
        deck_m: Some(PIER_DECK_M),
    },
    Start {
        name: "arcade",
        description: "on Santa Monica Pier, outside a door of the arcade, facing in",
        latitude_deg: 34.009_206,
        longitude_deg: -118.497_081,
        heading_deg: 45.6,
        deck_m: Some(PIER_DECK_M),
    },
    Start {
        name: "carousel",
        description: "on Santa Monica Pier, outside a door of the carousel building, facing in",
        latitude_deg: 34.010_204,
        longitude_deg: -118.496_289,
        heading_deg: 135.0,
        deck_m: Some(PIER_DECK_M),
    },
    Start {
        name: "telescope",
        description: "at the far end of Santa Monica Pier, behind a coin telescope that looks out \
                      to sea",
        latitude_deg: 34.007_597,
        longitude_deg: -118.500_159,
        heading_deg: 270.0,
        deck_m: Some(PIER_DECK_M),
    },
    Start {
        name: "chess",
        description: "before the chess tables on the beach just south of Santa Monica Pier",
        latitude_deg: 34.009_515,
        longitude_deg: -118.495_110,
        heading_deg: 225.0,
        deck_m: None,
    },
    Start {
        name: "rings",
        description: "under the first of the rings of the original Muscle Beach, southeast of \
                      Santa Monica Pier",
        latitude_deg: 34.008_954,
        longitude_deg: -118.494_740,
        heading_deg: 315.0,
        deck_m: None,
    },
    Start {
        name: "village",
        description: "Pacific Palisades village, on the street, facing west along it",
        latitude_deg: 34.04553,
        longitude_deg: -118.52571,
        heading_deg: 270.0,
        deck_m: None,
    },
    Start {
        name: "bluff",
        description: "The coast highway under the Palisades Park bluff, facing the pier",
        latitude_deg: 34.01640,
        longitude_deg: -118.50160,
        heading_deg: 150.0,
        deck_m: None,
    },
    Start {
        name: "shop",
        description: "a few steps outside the door of a general store by the Third Street \
                      Promenade in Santa Monica, facing in",
        latitude_deg: 34.015151,
        longitude_deg: -118.496663,
        heading_deg: 136.0,
        deck_m: None,
    },
    Start {
        name: "stables",
        description: "the yard of the stables at Will Rogers State Historic Park in Pacific \
                      Palisades, facing the horses",
        latitude_deg: 34.056_56,
        longitude_deg: -118.512_42,
        heading_deg: 135.0,
        deck_m: None,
    },
    Start {
        name: "trail",
        description: "where the fire road up Sullivan Ridge begins in the hills above Pacific \
                      Palisades, by dirt bikes",
        latitude_deg: 34.066_40,
        longitude_deg: -118.505_25,
        heading_deg: 325.0,
        deck_m: None,
    },
    Start {
        name: "golf",
        description: "below the clubhouse of the Riviera Country Club in Pacific Palisades, \
                      by the golf carts",
        latitude_deg: 34.049_40,
        longitude_deg: -118.499_50,
        heading_deg: 180.0,
        deck_m: None,
    },
    Start {
        name: "airport",
        description: "the north-east end of the Santa Monica Airport runway, facing down it \
                      toward the sea, beside the aeroplane",
        latitude_deg: 34.01901,
        longitude_deg: -118.44697,
        heading_deg: 225.0,
        deck_m: None,
    },
    Start {
        name: "jets",
        description: "the south apron of Santa Monica Airport, before the jets and the heavy \
                      helicopters",
        latitude_deg: 34.015_44,
        longitude_deg: -118.450_42,
        heading_deg: 222.0,
        deck_m: None,
    },
];

/// The Pacific Wheel's name, as it is on the map.
const PACIFIC_WHEEL: &str = "Pacific Wheel";
/// Where the middle of the Pacific Wheel's axle is over, in degrees north
/// and east: the middle of its outline on the map.
const PACIFIC_WHEEL_AT_DEG: (f64, f64) = (34.008_227_5, -118.497_834);
/// The height of the pier's deck under it, in metres, as in the tiles.
const PIER_DECK_M: f64 = 7.2;

/// The big wheels of the world: the Pacific Wheel on Santa Monica Pier,
/// which the map has only as a block. Its outline there runs north and
/// south, so its axle points east.
pub fn big_wheels() -> Vec<PlacedWheel> {
    vec![PlacedWheel {
        name: PACIFIC_WHEEL.to_owned(),
        foot: Geodetic::from_degrees(PACIFIC_WHEEL_AT_DEG.0, PACIFIC_WHEEL_AT_DEG.1, PIER_DECK_M),
        facing_rad: FRAC_PI_2,
        shape: WheelShape::default(),
    }]
}

/// Where the volleyball courts on the sand north of the pier are, in
/// degrees north and east. The map has none there to go by, so these are
/// placed by us, in the open beside the "beach" start.
const COURTS_AT_DEG: [(f64, f64); 2] = [(34.009_713, -118.498_185), (34.009_803, -118.498_078)];
/// The compass direction the shore runs in there, in degrees.
const SHORE_RUNS_DEG: f64 = 315.0;

/// The volleyball courts of the world: two on the beach at Santa Monica,
/// side by side and laid along the shore.
pub fn volleyball_courts() -> Vec<PlacedCourt> {
    COURTS_AT_DEG
        .iter()
        .map(|(latitude_deg, longitude_deg)| PlacedCourt {
            name: "Santa Monica Beach".to_owned(),
            middle: Geodetic::from_degrees(*latitude_deg, *longitude_deg, 0.0),
            facing_rad: SHORE_RUNS_DEG.to_radians(),
        })
        .collect()
}

/// Where nobody settles down on the beach with an umbrella or a towel and nothing grows, each with how far
/// round it, in metres: the volleyball courts.
pub fn beach_kept_clear() -> Vec<(Geodetic, f64)> {
    let courts = volleyball_courts().into_iter();
    courts
        .map(|court| (court.middle, COURT_KEPT_CLEAR_M))
        .collect()
}

/// The beds of eelgrass off Las Tunas Beach, in degrees north and east, and how far each reaches,
/// in metres. Surveys of the bay find it in small beds that come and go off its north-western
/// shore, ten to twelve metres down, and none between Topanga and Santa Monica. That it grows
/// off Las Tunas is known from blades on the beach; where just is a guess.
const EELGRASS_DEG: [(f64, f64, f64); 3] = [
    (34.034_9, -118.599_0, 28.0),
    (34.034_8, -118.593_8, 32.0),
    (34.034_4, -118.592_2, 24.0),
];

/// Where eelgrass grows on the floor of the sea.
pub fn eelgrass() -> Vec<EelgrassBed> {
    let beds = EELGRASS_DEG.iter();
    beds.map(|(latitude_deg, longitude_deg, reach_m)| EelgrassBed {
        latitude_deg: *latitude_deg,
        longitude_deg: *longitude_deg,
        reach_m: *reach_m,
    })
    .collect()
}

/// Where the barge lies that fireworks are let off from, in degrees north and east: off the
/// end of the pier, clear of the boats.
const BARGE_AT_DEG: (f64, f64) = (34.005_2, -118.504_2);
/// How high its deck is, in metres above the ellipsoid.
const BARGE_DECK_M: f64 = 2.0;

/// Where fireworks are let off from on the nights that have them.
pub fn fireworks_from() -> Geodetic {
    Geodetic::from_degrees(BARGE_AT_DEG.0, BARGE_AT_DEG.1, BARGE_DECK_M)
}

/// The middle of the way of an air show, in degrees north and east: some 550 metres off the
/// beach beside the pier, and which way is out to sea from there, in degrees clockwise from
/// north.
const AIR_SHOW_AT_DEG: (f64, f64) = (34.005_9, -118.501_7);
const AIR_SHOW_SEAWARD_DEG: f64 = 230.0;

/// Where aeroplanes show figures over the sea on the days that have an air show.
pub fn air_show_at() -> ShowSite {
    ShowSite {
        middle: Geodetic::from_degrees(AIR_SHOW_AT_DEG.0, AIR_SHOW_AT_DEG.1, 0.0),
        seaward_rad: AIR_SHOW_SEAWARD_DEG.to_radians(),
    }
}

/// A place on a way through the air: degrees north and east, and metres up.
type Fix = (f64, f64, f64);
/// Those that leave the airport of Los Angeles over the sea and go on up the coast or out
/// over the ocean.
const UP_THE_COAST: [Fix; 6] = [
    (33.943, -118.430, 120.0),
    (33.935, -118.500, 750.0),
    (33.930, -118.620, 1_700.0),
    (33.965, -118.760, 2_900.0),
    (34.080, -118.870, 4_200.0),
    (34.350, -119.000, 6_300.0),
];
const OUT_TO_SEA: [Fix; 5] = [
    (33.949, -118.430, 120.0),
    (33.940, -118.520, 950.0),
    (33.900, -118.700, 2_500.0),
    (33.840, -118.950, 4_600.0),
    (33.780, -119.350, 7_600.0),
];
/// Those that come in from the north west over the bay and Santa Monica, and turn back
/// west to land far beyond the city.
const OVER_THE_BAY: [Fix; 5] = [
    (34.080, -119.150, 4_400.0),
    (34.035, -118.750, 3_000.0),
    (34.010, -118.480, 2_150.0),
    (34.000, -118.200, 1_900.0),
    (33.990, -117.950, 1_500.0),
];
/// Those that pass high over the city on their way to somewhere else.
const HIGH_SOUTH: [Fix; 3] = [
    (34.700, -119.050, 10_700.0),
    (34.050, -118.520, 10_700.0),
    (33.500, -118.080, 10_700.0),
];
const HIGH_EAST: [Fix; 3] = [
    (33.850, -119.300, 11_300.0),
    (34.000, -118.600, 11_300.0),
    (34.200, -117.700, 11_300.0),
];

/// Along the beaches from Malibu to the south, where an airship drifts by day.
const ALONG_THE_BEACHES: [Fix; 7] = [
    (34.0200, -118.9300, 330.0),
    (34.0290, -118.7000, 330.0),
    (34.0310, -118.5600, 330.0),
    (34.0130, -118.5080, 320.0),
    (33.9850, -118.4830, 320.0),
    (33.9000, -118.4300, 330.0),
    (33.7600, -118.4500, 380.0),
];

/// Where paragliders set out, on a ridge over the Palisades.
const RIDGE: Fix = (34.0725, -118.5405, 410.0);
/// Where they find rising air on their way down: the middle of their circles, with the height
/// they come in at, how much they gain there, in metres, and how many times they go round.
const RISING_AIR: [(Fix, f64, usize); 3] = [
    ((34.0700, -118.5370, 440.0), 130.0, 3),
    ((34.0610, -118.5400, 440.0), 90.0, 2),
    ((34.0480, -118.5390, 330.0), 60.0, 2),
];
/// How they come in over the bluffs and land on the beach.
const TO_THE_BEACH: [Fix; 4] = [
    (34.0405, -118.5385, 180.0),
    (34.0372, -118.5368, 95.0),
    (34.0355, -118.5388, 40.0),
    (34.0366, -118.5404, 2.5),
];
/// How wide the circles are that they climb in, from the middle, in degrees of latitude: 78 m.
const CIRCLES_DEG: f64 = 0.0007;
/// Of how many places a circle is made.
const CIRCLE_PARTS: usize = 8;

/// The way of a paraglider from the hills to the beach.
fn soaring() -> Vec<Fix> {
    let mut fixes = vec![RIDGE];
    for ((north, east, from_m), gains_m, turns) in RISING_AIR {
        let parts = turns * CIRCLE_PARTS;
        for part in 0..=parts {
            let turned = part as f64 / CIRCLE_PARTS as f64 * std::f64::consts::TAU;
            let (sin, cos) = turned.sin_cos();
            fixes.push((
                north + CIRCLES_DEG * cos,
                east - CIRCLES_DEG * sin / north.to_radians().cos(),
                from_m + gains_m * part as f64 / parts as f64,
            ));
        }
    }
    fixes.extend(TO_THE_BEACH);
    fixes
}

/// The ways airliners, an airship and paragliders take over the region. They are near those flown there, with heights
/// and times of our own.
pub fn air_routes() -> Vec<AirRoute> {
    let route = |fixes: &[Fix], speed_m_s: f64, every_s: f64, leaves_trails: bool| AirRoute {
        sort: AirSort::Airliner,
        points: fixes
            .iter()
            .map(|(north, east, up_m)| Geodetic::from_degrees(*north, *east, *up_m))
            .collect(),
        speed_m_s,
        every_s,
        share: 0.75,
        leaves_trails,
    };
    vec![
        route(&UP_THE_COAST, 125.0, 190.0, false),
        route(&OUT_TO_SEA, 130.0, 150.0, false),
        route(&OVER_THE_BAY, 135.0, 170.0, false),
        route(&HIGH_SOUTH, 235.0, 260.0, true),
        route(&HIGH_EAST, 240.0, 330.0, true),
        AirRoute {
            sort: AirSort::Airship,
            ..route(&ALONG_THE_BEACHES, 14.0, 4_800.0, false)
        },
        AirRoute {
            sort: AirSort::Paraglider,
            ..route(&soaring(), 10.0, 210.0, false)
        },
    ]
}

/// A place on a way over the sea: degrees north and east, and how far to the right of it boats
/// keep at most, in metres.
type Buoy = (f64, f64, f64);
/// Out of the marina: down its main channel, between the jetties and round the north end of
/// the breakwater.
const OUT_OF_THE_MARINA: [Buoy; 9] = [
    (33.9800, -118.4481, 30.0),
    (33.9693, -118.4481, 60.0),
    (33.9672, -118.4493, 60.0),
    (33.9661, -118.4513, 60.0),
    (33.9640, -118.4557, 60.0),
    (33.9620, -118.4609, 45.0),
    (33.9631, -118.4634, 28.0),
    (33.9652, -118.4656, 28.0),
    (33.9690, -118.4712, 60.0),
];
/// Along the beaches as far as the pier.
const TO_THE_PIER: [Buoy; 5] = [
    (33.9780, -118.4840, 150.0),
    (33.9960, -118.5080, 150.0),
    (34.0060, -118.5230, 120.0),
    (33.9980, -118.5300, 150.0),
    (33.9760, -118.4980, 200.0),
];
/// Along the Palisades and back farther out.
const TO_TOPANGA: [Buoy; 7] = [
    (33.9770, -118.4880, 250.0),
    (33.9980, -118.5170, 250.0),
    (34.0170, -118.5430, 250.0),
    (34.0270, -118.5790, 200.0),
    (34.0190, -118.5930, 200.0),
    (33.9990, -118.5620, 300.0),
    (33.9760, -118.5080, 250.0),
];
/// Far out over the bay.
const OVER_THE_BAY_BY_SEA: [Buoy; 6] = [
    (33.9660, -118.5000, 200.0),
    (33.9900, -118.5550, 400.0),
    (34.0130, -118.6150, 400.0),
    (34.0000, -118.6400, 300.0),
    (33.9720, -118.5800, 400.0),
    (33.9600, -118.5100, 200.0),
];

/// Where people on paddleboards go, from beach to beach outside the breakers: north of the
/// pier, and south of it.
const ALONG_THE_NORTH_BEACH: [Buoy; 5] = [
    (34.0125, -118.5049, 8.0),
    (34.0115, -118.5063, 25.0),
    (34.0175, -118.5146, 45.0),
    (34.0236, -118.5236, 25.0),
    (34.0247, -118.5224, 8.0),
];
const ALONG_THE_SOUTH_BEACH: [Buoy; 5] = [
    (34.0010, -118.4945, 8.0),
    (33.9995, -118.4965, 25.0),
    (33.9935, -118.4900, 45.0),
    (33.9880, -118.4845, 25.0),
    (33.9890, -118.4825, 8.0),
];
/// How fast they go, in metres per second, and how often one may set out each way, in seconds.
const PADDLES_M_S: f64 = 1.4;
const PADDLES_EVERY_S: f64 = 200.0;

/// A way for people on paddleboards.
fn paddled<'a>(way: impl Iterator<Item = &'a Buoy>) -> SeaRoute {
    SeaRoute {
        points: way
            .map(|(north, east, right_m)| (Geodetic::from_degrees(*north, *east, 0.0), *right_m))
            .collect(),
        speed_m_s: PADDLES_M_S,
        every_s: PADDLES_EVERY_S,
        share: 0.6,
        sort: SeaSort::Paddles,
    }
}

/// Where windsurfers and kitesurfers go back and forth across the wind, each a beach they set
/// out from and the two ends of their reaches off it: Will Rogers Beach, and Venice.
const REACHES_OFF_WILL_ROGERS: [Buoy; 3] = [
    (34.0262, -118.5252, 0.0),
    (34.0165, -118.5205, 0.0),
    (34.0268, -118.5385, 0.0),
];
const REACHES_OFF_VENICE: [Buoy; 3] = [
    (33.9880, -118.4830, 0.0),
    (33.9855, -118.4895, 0.0),
    (33.9975, -118.5025, 0.0),
];
/// How often they go back and forth before they come in, how far aside of the middle of a reach
/// they keep at most, in metres, how fast they go, in metres per second, and how often one may
/// set out, in seconds.
const REACHES: usize = 4;
const REACH_ASIDE_M: f64 = 90.0;
const WINDSURFERS_M_S: f64 = 7.5;
const KITESURFERS_M_S: f64 = 9.0;
const BLOWN_EVERY_S: f64 = 260.0;

/// The way ships take past the bay, from Point Dume towards Long Beach, far out.
const PAST_THE_BAY: [Buoy; 4] = [
    (33.9500, -118.9000, 900.0),
    (33.8700, -118.7000, 900.0),
    (33.7700, -118.5300, 900.0),
    (33.6600, -118.4000, 900.0),
];
/// Where a ship lies that brings oil to El Segundo, and where its bow points: into the swell.
const OFF_EL_SEGUNDO: [Buoy; 2] = [(33.9060, -118.4620, 0.0), (33.9040, -118.4720, 0.0)];
/// How fast ships go, in metres per second, and how often one may come by each way, in seconds.
const SHIPS_M_S: f64 = 8.0;
const SHIPS_EVERY_S: f64 = 3_600.0;

/// A way for people on boards that the wind pulls: out from the beach, back and forth, and in.
fn blown(beach: &[Buoy; 3], speed_m_s: f64, sort: SeaSort) -> SeaRoute {
    let [ashore, one_end, other_end] = beach;
    let place = |at: &Buoy, right_m: f64| (Geodetic::from_degrees(at.0, at.1, 0.0), right_m);
    let halfway = (
        (one_end.0 + other_end.0) * 0.5,
        (one_end.1 + other_end.1) * 0.5,
        0.0,
    );
    let mut points = vec![place(ashore, 0.0)];
    for reach in 0..REACHES {
        let end = if reach.is_multiple_of(2) {
            one_end
        } else {
            other_end
        };
        points.push(place(end, 0.0));
        points.push(place(&halfway, REACH_ASIDE_M));
    }
    points.push(place(one_end, 0.0));
    points.push(place(ashore, 0.0));
    SeaRoute {
        points,
        speed_m_s,
        every_s: BLOWN_EVERY_S,
        share: 0.7,
        sort,
    }
}

/// A way for ships, which lie where it begins if they do not go.
fn shipped<'a>(way: impl Iterator<Item = &'a Buoy>, speed_m_s: f64) -> SeaRoute {
    SeaRoute {
        speed_m_s,
        every_s: SHIPS_EVERY_S,
        share: 0.8,
        sort: SeaSort::Ships,
        ..paddled(way)
    }
}

/// The ways boats take over the bay by day, all out of the marina and home again, those of
/// people on boards along the beaches, and those of ships far out. They are of our own making.
pub fn sea_routes() -> Vec<SeaRoute> {
    let route = |far: &[Buoy], speed_m_s: f64, every_s: f64, sort: SeaSort| {
        let out = OUT_OF_THE_MARINA.iter();
        let home = OUT_OF_THE_MARINA.iter().rev();
        let way = out.chain(far).chain(home);
        SeaRoute {
            points: way
                .map(|(north, east, right_m)| {
                    (Geodetic::from_degrees(*north, *east, 0.0), *right_m)
                })
                .collect(),
            speed_m_s,
            every_s,
            share: 0.75,
            sort,
        }
    };
    vec![
        route(&TO_THE_PIER, 2.6, 330.0, SeaSort::Sails),
        route(&TO_TOPANGA, 3.2, 300.0, SeaSort::Sails),
        route(&TO_THE_PIER, 5.5, 700.0, SeaSort::Motors),
        route(&OVER_THE_BAY_BY_SEA, 8.0, 420.0, SeaSort::Motors),
        paddled(ALONG_THE_NORTH_BEACH.iter()),
        paddled(ALONG_THE_NORTH_BEACH.iter().rev()),
        paddled(ALONG_THE_SOUTH_BEACH.iter()),
        paddled(ALONG_THE_SOUTH_BEACH.iter().rev()),
        blown(
            &REACHES_OFF_WILL_ROGERS,
            WINDSURFERS_M_S,
            SeaSort::Windsurfers,
        ),
        blown(&REACHES_OFF_VENICE, WINDSURFERS_M_S, SeaSort::Windsurfers),
        blown(
            &REACHES_OFF_WILL_ROGERS,
            KITESURFERS_M_S,
            SeaSort::Kitesurfers,
        ),
        blown(&REACHES_OFF_VENICE, KITESURFERS_M_S, SeaSort::Kitesurfers),
        shipped(PAST_THE_BAY.iter(), SHIPS_M_S),
        shipped(PAST_THE_BAY.iter().rev(), SHIPS_M_S),
        shipped(OFF_EL_SEGUNDO.iter(), 0.0),
    ]
}

/// Where coin telescopes stand and which way each looks when nobody has turned it, in degrees
/// north and east and by the compass: along the rails of the pier, and at the edge of the bluff
/// in Palisades Park. They are of our own making.
const TELESCOPES_ON_THE_PIER: [(f64, f64, f64); 3] = [
    (34.007595, -118.500172, 270.0),
    (34.007840, -118.499700, 340.0),
    (34.007933, -118.499063, 135.0),
];
const TELESCOPES_IN_THE_PARK: [(f64, f64, f64); 2] = [
    (34.015724, -118.500435, 225.0),
    (34.016007, -118.500736, 225.0),
];

/// The coin telescopes.
pub fn telescopes() -> Vec<PlacedTelescope> {
    let on_the_pier = TELESCOPES_ON_THE_PIER
        .iter()
        .map(|at| (at, Some(PIER_DECK_M)));
    let in_the_park = TELESCOPES_IN_THE_PARK.iter().map(|at| (at, None));
    on_the_pier
        .chain(in_the_park)
        .map(|((north, east, faces_deg), deck_m)| PlacedTelescope {
            at: Geodetic::from_degrees(*north, *east, 0.0),
            faces_rad: faces_deg.to_radians(),
            deck_m,
        })
        .collect()
}

/// The middle of the chess park on the beach just south of Santa Monica Pier, in degrees north
/// and east, as the Atlas Obscura's page on the International Chess Park has it but a few
/// metres towards the sea, off the path.
const CHESS_PARK_DEG: (f64, f64) = (34.009_420, -118.495_225);
/// The compass direction its rows of tables run and how the tables stand: how many rows
/// and how many tables there are in each, and how far apart both are, in metres. The park's
/// own plan is in none of the sources, so this is a likely one.
const CHESS_ROWS_FACE_DEG: f64 = 315.0;
const CHESS_ROWS: (u32, u32) = (2, 5);
const CHESS_APART_M: (f64, f64) = (4.4, 2.6);

/// The chess tables.
pub fn chess_tables() -> Vec<PlacedChessTable> {
    let (north, east) = CHESS_PARK_DEG;
    let frame = LocalFrame::at(Geodetic::from_degrees(north, east, 0.0));
    let (sin, cos) = CHESS_ROWS_FACE_DEG.to_radians().sin_cos();
    let (rows, in_a_row) = CHESS_ROWS;
    let from_middle = |index: u32, count: u32| f64::from(index) - f64::from(count - 1) * 0.5;
    (0..rows * in_a_row)
        .map(|index| {
            let across_m = from_middle(index / in_a_row, rows) * CHESS_APART_M.0;
            let along_m = from_middle(index % in_a_row, in_a_row) * CHESS_APART_M.1;
            // East is +X and north is -Z.
            let offset = DVec3::new(
                sin * along_m + cos * across_m,
                0.0,
                sin * across_m - cos * along_m,
            );
            PlacedChessTable {
                at: Geodetic::from_ecef(frame.to_world(offset)),
                faces_rad: (CHESS_ROWS_FACE_DEG - 90.0).to_radians(),
            }
        })
        .collect()
}

/// The middle of the row of ten rings of the original Muscle Beach, in degrees north and
/// east, and the compass direction it runs, in degrees. It is beside Ocean Front Walk where
/// one comes from the pier; the place along the walk to the metre is a guess.
const RINGS_DEG: (f64, f64, f64) = (34.009_020, -118.494_820, 315.0);

/// The rows of rings to swing along.
pub fn rings() -> Vec<PlacedRings> {
    let (north, east, along_deg) = RINGS_DEG;
    vec![PlacedRings {
        at: Geodetic::from_degrees(north, east, 0.0),
        along_rad: along_deg.to_radians(),
    }]
}

/// Where the carousel's organ stands, in degrees north and east: in the
/// eastern corner of the Looff Hippodrome at the foot of the pier.
const ORGAN_AT_DEG: (f64, f64) = (34.010_083, -118.495_992);
/// How high the organ is above the deck, in metres.
const ORGAN_ABOVE_M: f64 = 2.0;
/// The hours the carousel turns between.
const CAROUSEL_HOURS: (f64, f64) = (10.0, 22.0);

/// What stands somewhere and plays by itself: the band organ of the
/// carousel at Santa Monica Pier.
pub fn fixed_sounds() -> Vec<FixedSound> {
    vec![FixedSound {
        recipe: Recipe::Organ,
        at: Geodetic::from_degrees(ORGAN_AT_DEG.0, ORGAN_AT_DEG.1, PIER_DECK_M + ORGAN_ABOVE_M),
        hours: CAROUSEL_HOURS,
    }]
}

/// What the far parts of the city have, as text: see its first lines.
const FAR_PLACES: &str = include_str!("far_places.txt");

/// A place in the far parts of the city: what it is called, where it is, in degrees north and
/// east, and the compass direction somebody there faces, in degrees.
type FarPlace = (&'static str, f64, f64, f64);

/// What of a line of the far places is of a kind. `None` for another kind, and for a line that
/// cannot be read.
fn far_place(line: &'static str, kind: &str) -> Option<FarPlace> {
    let rest = line.strip_prefix(kind)?.strip_prefix(' ')?;
    let mut parts = rest.splitn(4, ' ');
    let mut degrees = || parts.next()?.parse::<f64>().ok();
    let (north, east, heading_deg) = (degrees()?, degrees()?, degrees()?);
    Some((parts.next()?.trim(), north, east, heading_deg))
}

/// The far places of a kind, each called what `name` makes of the name it has.
fn far_refuges(kind: &str, name: impl Fn(&str) -> String) -> Vec<Refuge> {
    FAR_PLACES
        .lines()
        .filter_map(|line| far_place(line, kind))
        .map(|(called, north, east, heading_deg)| Refuge {
            name: name(called),
            place: Geodetic::from_degrees(north, east, 0.0),
            heading_rad: heading_deg.to_radians(),
        })
        .collect()
}

/// Where cabs go near home: what each place is called, its latitude and longitude in
/// degrees, and the compass direction someone who gets out faces, in degrees.
const CABS_GO_TO: [(&str, f64, f64, f64); 9] = [
    ("Santa Monica Pier", 34.011_60, -118.495_20, 225.0),
    ("Third Street Promenade", 34.015_460, -118.496_450, 316.0),
    ("Santa Monica Beach", 34.010_00, -118.498_30, 225.0),
    ("Palisades Village", 34.045_53, -118.525_71, 270.0),
    ("Will Rogers State Park", 34.054_70, -118.512_70, 0.0),
    ("Getty Villa", 34.044_00, -118.565_00, 0.0),
    ("Santa Monica Airport", 34.019_01, -118.446_97, 225.0),
    ("Riviera Country Club", 34.049_40, -118.499_50, 180.0),
    ("Sullivan Ridge trail", 34.066_40, -118.505_25, 325.0),
];

/// The places a cab called with the phone goes to.
pub fn cab_stops() -> Vec<CabStop> {
    CABS_GO_TO
        .iter()
        .map(|(name, latitude_deg, longitude_deg, heading_deg)| CabStop {
            name: (*name).to_owned(),
            place: Geodetic::from_degrees(*latitude_deg, *longitude_deg, 0.0),
            heading_rad: heading_deg.to_radians(),
        })
        .chain(far_refuges("cab", str::to_owned).into_iter().map(|stop| {
            let Refuge {
                name,
                place,
                heading_rad,
            } = stop;
            CabStop {
                name,
                place,
                heading_rad,
            }
        }))
        .collect()
}

/// The hospitals that are nearest to the town: what each is called, where somebody who
/// leaves it stands, in degrees north and east, and the way they face, in degrees.
const HOSPITALS: [(&str, f64, f64, f64); 3] = [
    ("the hospital on 16th Street", 34.027_10, -118.486_60, 225.0),
    (
        "the hospital on Santa Monica Boulevard",
        34.030_20,
        -118.479_40,
        135.0,
    ),
    ("the hospital in Westwood", 34.066_74, -118.446_74, 225.0),
];

/// The police station of Santa Monica, by the city hall, in the same way.
const POLICE_STATIONS: [(&str, f64, f64, f64); 1] = [(
    "the police station on Olympic Drive",
    34.011_30,
    -118.490_50,
    225.0,
)];

/// The halls guests are driven to on evenings of the awards season: the door of each, by the
/// outline of its building in Overture Maps, and the way out of it, in degrees.
const HALLS: [(&str, f64, f64, f64); 1] = [(
    "the civic auditorium on Main Street",
    34.009_08,
    -118.489_71,
    235.0,
)];

/// The fire stations, which fire engines and ambulances set out from, as listed in Overture
/// Maps' places of December 2024.
const FIRE_STATIONS: [(&str, f64, f64, f64); 12] = [
    ("Fire Station 1", 34.019282, -118.492851, 0.0),
    ("Fire Station 2", 34.006636, -118.483774, 0.0),
    ("Fire Station 3", 34.028942, -118.482462, 0.0),
    ("Fire Station 5", 34.014469, -118.456741, 0.0),
    ("Fire Station 19", 34.058370, -118.479451, 0.0),
    ("Fire Station 23", 34.042251, -118.554317, 0.0),
    ("Fire Station 37", 34.059729, -118.449080, 0.0),
    ("Fire Station 59", 34.036687, -118.444473, 0.0),
    ("Fire Station 62", 34.005883, -118.428346, 0.0),
    ("Fire Station 63", 33.991203, -118.459323, 0.0),
    ("Fire Station 69", 34.044921, -118.522589, 0.0),
    ("Fire Station 92", 34.044023, -118.420333, 0.0),
];
/// Where rescue helicopters stand: the airport of the valley, over the mountains.
const AIR_BASES: [(&str, f64, f64, f64); 1] = [("Van Nuys", 34.2130, -118.4970, 0.0)];
/// Where rescue boats lie.
const BOAT_BASES: [(&str, f64, f64, f64); 1] = [("Marina del Rey", 33.970005, -118.446323, 0.0)];

/// How far before their tower a lifeguard stands, in metres.
const BEFORE_TOWER_M: f64 = 4.5;

fn refuges(list: &[(&str, f64, f64, f64)]) -> Vec<Refuge> {
    list.iter()
        .map(|(name, latitude_deg, longitude_deg, heading_deg)| Refuge {
            name: (*name).to_owned(),
            place: Geodetic::from_degrees(*latitude_deg, *longitude_deg, 0.0),
            heading_rad: heading_deg.to_radians(),
        })
        .collect()
}

/// The hospitals players who are badly hurt are brought to.
pub fn hospitals() -> Vec<Refuge> {
    let mut all = refuges(&HOSPITALS);
    all.extend(far_refuges("hospital", |place| {
        format!("the hospital in {place}")
    }));
    all
}

/// The police stations players are taken to.
pub fn police_stations() -> Vec<Refuge> {
    let mut all = refuges(&POLICE_STATIONS);
    all.extend(far_refuges("police", |place| {
        format!("the police station in {place}")
    }));
    all
}

/// The halls where films are given their prizes.
pub fn halls() -> Vec<Refuge> {
    refuges(&HALLS)
}

/// Where fire engines, ambulances, rescue helicopters and rescue boats have their stations.
pub fn rescue_stations() -> RescueStations {
    let mut fire = refuges(&FIRE_STATIONS);
    fire.extend(far_refuges("fire", str::to_owned));
    RescueStations {
        fire,
        air: refuges(&AIR_BASES),
        boats: refuges(&BOAT_BASES),
    }
}

/// Where lifeguards keep watch: on the sand before each tower, facing the sea.
pub fn lifeguard_posts() -> Vec<Refuge> {
    earth_landmarks::lifeguard_towers()
        .map(|(foot, sea_rad)| {
            let ahead = DVec3::new(sea_rad.sin(), 0.0, -sea_rad.cos()) * BEFORE_TOWER_M;
            Refuge {
                name: "a lifeguard tower".to_owned(),
                place: Geodetic::from_ecef(LocalFrame::at(foot).to_world(ahead)),
                heading_rad: sea_rad,
            }
        })
        .collect()
}

/// Where the horses of Will Rogers State Historic Park wait: in the yard between the big
/// barn and the smaller ones, in degrees north and east, and the compass direction they
/// face, in degrees.
const STABLES_AT_DEG: (f64, f64, f64) = (34.056_49, -118.512_27, 315.0);
/// How many horses wait there.
const HORSES: u32 = 5;

/// The stables of the world, where horses wait to be ridden.
pub fn stables() -> Vec<Stable> {
    let (latitude_deg, longitude_deg, heading_deg) = STABLES_AT_DEG;
    vec![Stable {
        name: "Will Rogers State Historic Park".to_owned(),
        place: Geodetic::from_degrees(latitude_deg, longitude_deg, 0.0),
        heading_rad: heading_deg.to_radians(),
        horses: HORSES,
    }]
}

/// Where somebody new steps into the world, in degrees north and east, and the compass
/// direction they face, in degrees: on the open sand before Santa Monica Pier, with the
/// sea, the wheel and the coaster in sight, a few steps from things to try and far from
/// any traffic.
const NEWCOMERS_START_DEG: (f64, f64, f64) = (34.010_250, -118.498_000, 190.0);
/// Where the rides of the pier are gone to: before the wheel, on the deck.
const RIDES_AT_DEG: (f64, f64) = (34.008_220, -118.498_030);
/// Where one goes into the sea: the wet sand, straight down from where somebody new starts.
const SHORE_AT_DEG: (f64, f64) = (34.009_400, -118.499_200);
/// Where somebody new is sent to buy something: before the door of a general store on the
/// Third Street Promenade.
const SHOP_AT_DEG: (f64, f64) = (34.015_460, -118.496_450);
/// What else there is to do, with what the lists call it and where it is, in degrees north
/// and east. What is worth going a long way for comes first.
///
/// Of those that are called the same only the nearest is offered, so the far parts of the city
/// have their own aeroplanes, beaches and trains, and home has no longer list for it.
const OUTINGS_DEG: &[(&str, f64, f64)] = &[
    (
        "Horses to ride at Will Rogers park",
        34.056_560,
        -118.512_420,
    ),
    (AEROPLANE, 34.018_035, -118.447_015),
    (
        "A jet and a heavy helicopter to fly",
        34.015_14,
        -118.450_71,
    ),
    (
        "Dirt bikes for jumps and riding on one wheel",
        34.056_96,
        -118.528_69,
    ),
    (TRAM, 34.013_950, -118.491_480),
    ("Tide pools and a sea cave", 34.039_720, -118.578_600),
    (
        "A lift up to flats with somebody in",
        34.015_061,
        -118.491_914,
    ),
    (
        "A fire station with its engine inside",
        34.019_190,
        -118.492_850,
    ),
    (
        "Marisol, whose boat has got loose",
        34.012_350,
        -118.500_850,
    ),
    (
        "Rhea, who needs eight after an earthquake",
        34.047_080,
        -118.525_570,
    ),
    (
        "Juno, who has two teams clean the beach",
        34.011_210,
        -118.499_940,
    ),
    (
        "Greta, who does not want to walk alone",
        34.022_320,
        -118.507_770,
    ),
    ("Bram, on a dark corner", 34.016_180, -118.498_880),
    (
        "Pilar, who seeks whoever waters the trees",
        34.046_680,
        -118.526_067,
    ),
    (
        "Edith, who wants six pictures of home",
        34.017_610,
        -118.502_310,
    ),
    (
        "Nell, whose friend is hurt on the trail",
        34.056_720,
        -118.514_700,
    ),
    (
        "Milo, who has to be in two places at once",
        34.017_140,
        -118.495_880,
    ),
    (
        "June, who wonders where her brother goes",
        34.018_560,
        -118.503_520,
    ),
    (
        "Rosa, who lost a ring in the sand",
        34.012_620,
        -118.498_520,
    ),
    (
        "Games for prizes and an arcade on the pier",
        34.009_237,
        -118.497_199,
    ),
    (
        "A cover in the road to climb down under",
        34.015_648,
        -118.494_299,
    ),
    (
        "Bars and a dome to climb by the beach",
        34.008_275,
        -118.494_185,
    ),
    (
        "Bars with music, from five in the evening",
        34.016_913,
        -118.493_706,
    ),
    ("Chess tables by the beach", 34.009_515, -118.495_110),
    ("The rings of Muscle Beach", 34.008_954, -118.494_740),
    ("Telescopes that look out to sea", 34.015_724, -118.500_435),
    ("Telescopes that look out to sea", 34.007_597, -118.500_159),
    // At Hawthorne, Torrance, Long Beach, Compton, Van Nuys, Whiteman, El Monte and Fullerton:
    // on the aprons, where light aeroplanes stand.
    (AEROPLANE, 33.922_42, -118.328_82),
    (AEROPLANE, 33.795_02, -118.334_90),
    (AEROPLANE, 33.815_13, -118.160_01),
    (AEROPLANE, 33.889_20, -118.240_07),
    (AEROPLANE, 34.206_54, -118.487_75),
    (AEROPLANE, 34.259_97, -118.413_00),
    (AEROPLANE, 34.092_29, -118.030_46),
    (AEROPLANE, 33.872_45, -117.974_63),
    // At Venice, Manhattan Beach, San Pedro and Long Beach.
    (BEACH, 33.986_50, -118.475_80),
    (BEACH, 33.884_60, -118.412_00),
    (BEACH, 33.709_00, -118.280_00),
    (BEACH, 33.762_00, -118.170_00),
    (
        "The whole city from the observatory",
        34.118_20,
        -118.300_30,
    ),
];
/// What the lists call an airfield with aeroplanes that anybody may take, a beach, and a
/// station with trains.
const AEROPLANE: &str = "An aeroplane to fly at the airport";
const BEACH: &str = "The beach and the sea";
const TRAIN: &str = "A train to ride or drive";
const TRAM: &str = "Trams to ride or drive";

/// Which of them are on the deck of the pier: they are given with its height, so that nobody is
/// led to the sand under it.
const ON_THE_PIER_DEG: [(f64, f64); 2] = [(34.009_237, -118.497_199), (34.007_597, -118.500_159)];

/// Stations as something to do, each called `words`.
fn stations(words: &str, all: Vec<(String, Geodetic)>) -> impl Iterator<Item = Outing> {
    all.into_iter().map(move |(_, at)| Outing {
        words: words.to_owned(),
        at,
    })
}

/// How somebody new is received: where they step in, where their first steps lead, and what
/// there is to do.
pub fn newcomers() -> Newcomers {
    let outing = |words: &str, (latitude_deg, longitude_deg): (f64, f64)| Outing {
        words: words.to_owned(),
        at: Geodetic::from_degrees(latitude_deg, longitude_deg, 0.0),
    };
    let on_the_pier = |outing: Outing| Outing {
        at: Geodetic {
            height_m: PIER_DECK_M,
            ..outing.at
        },
        ..outing
    };
    let (north, east, heading_deg) = NEWCOMERS_START_DEG;
    Newcomers {
        welcome: false,
        start: Some((
            Geodetic::from_degrees(north, east, 0.0),
            heading_deg.to_radians(),
        )),
        fairground: Some(on_the_pier(outing("Rides on the pier", RIDES_AT_DEG))),
        shore: Some(outing(BEACH, SHORE_AT_DEG)),
        shop: Some(outing("Shops on the Promenade", SHOP_AT_DEG)),
        outings: OUTINGS_DEG
            .iter()
            .map(|(words, north, east)| {
                let outing = outing(words, (*north, *east));
                if ON_THE_PIER_DEG.contains(&(*north, *east)) {
                    on_the_pier(outing)
                } else {
                    outing
                }
            })
            .chain(stations(TRAIN, crate::transit::train_stations()))
            .chain(stations(TRAM, crate::transit::tram_stations()))
            .collect(),
        practice: Some(crate::scenarios::PRACTICE.to_owned()),
    }
}

/// The yards where vehicles wait: what each is called and what waits there, the middle of
/// the row in degrees north and east, the compass direction they face, in degrees, and how
/// many there are. The dirt bikes stand where fire roads and trails begin, the golf carts by
/// two clubhouses, and the kayaks lie off two beaches: their places are at the edge of the
/// water. The working machines stand in the yard of the city's works.
const YARDS: [(&str, YardKind, f64, f64, f64, u32); 11] = [
    (
        "Sullivan Ridge",
        YardKind::DirtBikes,
        34.066_47,
        -118.505_31,
        250.0,
        3,
    ),
    (
        "Temescal Canyon",
        YardKind::DirtBikes,
        34.056_96,
        -118.528_69,
        323.0,
        3,
    ),
    (
        "Los Liones Canyon",
        YardKind::DirtBikes,
        34.047_40,
        -118.560_05,
        331.0,
        2,
    ),
    (
        "Riviera Country Club",
        YardKind::GolfCarts,
        34.049_27,
        -118.499_50,
        180.0,
        4,
    ),
    (
        "Penmar Golf Course",
        YardKind::GolfCarts,
        34.006_55,
        -118.459_70,
        315.0,
        3,
    ),
    (
        "Santa Monica Beach",
        YardKind::Kayaks,
        34.003_90,
        -118.493_23,
        225.0,
        3,
    ),
    (
        "Will Rogers State Beach",
        YardKind::Kayaks,
        34.034_27,
        -118.535_61,
        200.0,
        3,
    ),
    // Where the city keeps its own machines, by the railway.
    (
        "City Yards",
        YardKind::Machines,
        34.025_534,
        -118.472_231,
        45.0,
        3,
    ),
    (
        "City Yards",
        YardKind::CarCarriers,
        34.025_750,
        -118.472_015,
        135.0,
        1,
    ),
    // On the apron south of the runway, between two taxiways, where no light aeroplanes stand.
    (
        "Santa Monica Airport",
        YardKind::Jets,
        34.015_14,
        -118.450_71,
        315.0,
        3,
    ),
    (
        "Santa Monica Airport",
        YardKind::HeavyHelicopters,
        34.014_69,
        -118.451_25,
        315.0,
        2,
    ),
];

/// The yards of the world, where dirt bikes, golf carts, kayaks, jets and heavy
/// helicopters wait.
pub fn yards() -> Vec<Yard> {
    YARDS
        .iter()
        .map(
            |(name, kind, latitude_deg, longitude_deg, heading_deg, count)| Yard {
                name: (*name).to_owned(),
                kind: *kind,
                place: Geodetic::from_degrees(*latitude_deg, *longitude_deg, 0.0),
                heading_rad: heading_deg.to_radians(),
                count: *count,
            },
        )
        .collect()
}

/// The start with the given name.
pub fn start(name: &str) -> Option<&'static Start> {
    STARTS.iter().find(|start| start.name == name)
}

/// The named views, in the order the tour visits them.
pub const PLACES: [Place; 8] = [
    Place {
        name: "globe",
        description: "the whole Earth from space, over the eastern Pacific",
        latitude_deg: 25.0,
        longitude_deg: -115.0,
        height_m: 14_000_000.0,
        heading_deg: 0.0,
        pitch_deg: -90.0,
        travel_seconds: 0.0,
    },
    Place {
        name: "california",
        description: "southern California from low orbit",
        latitude_deg: 33.6,
        longitude_deg: -118.6,
        height_m: 450_000.0,
        heading_deg: 0.0,
        pitch_deg: -90.0,
        travel_seconds: 8.0,
    },
    Place {
        name: "bay",
        description: "Santa Monica Bay from the south, the mountains behind",
        latitude_deg: 33.90,
        longitude_deg: -118.52,
        height_m: 6_000.0,
        heading_deg: 0.0,
        pitch_deg: -22.0,
        travel_seconds: 8.0,
    },
    Place {
        name: "street",
        description: "Wilshire Boulevard in Santa Monica, from the pavement",
        latitude_deg: 34.01835,
        longitude_deg: -118.49927,
        height_m: 1.0,
        heading_deg: 45.0,
        pitch_deg: 2.0,
        travel_seconds: 8.0,
    },
    Place {
        name: "village",
        description: "Pacific Palisades village and the streets around it, from low above",
        latitude_deg: 34.0400,
        longitude_deg: -118.5290,
        height_m: 420.0,
        heading_deg: 20.0,
        pitch_deg: -24.0,
        travel_seconds: 8.0,
    },
    Place {
        name: "pier",
        description: "Santa Monica Pier and the beach from just offshore",
        latitude_deg: 34.0030,
        longitude_deg: -118.5060,
        height_m: 350.0,
        heading_deg: 48.0,
        pitch_deg: -18.0,
        travel_seconds: 8.0,
    },
    Place {
        name: "palisades",
        description: "Pacific Palisades and the canyons above it, from over the shore",
        latitude_deg: 34.0250,
        longitude_deg: -118.5330,
        height_m: 900.0,
        heading_deg: 335.0,
        pitch_deg: -20.0,
        travel_seconds: 8.0,
    },
    Place {
        name: "ridge",
        description: "the view back to the ocean from above the Santa Monica Mountains",
        latitude_deg: 34.1000,
        longitude_deg: -118.5600,
        height_m: 1_100.0,
        heading_deg: 165.0,
        pitch_deg: -12.0,
        travel_seconds: 10.0,
    },
];

/// The place the client opens on when none is asked for.
pub const DEFAULT_PLACE: &str = "bay";

/// The place with the given name.
pub fn place(name: &str) -> Option<&'static Place> {
    PLACES.iter().find(|place| place.name == name)
}

/// A tour from space down to the Palisades, visiting every named place.
pub fn tour() -> Tour {
    let mut at_seconds = 0.0;
    Tour::new(
        PLACES
            .iter()
            .map(|place| {
                at_seconds += place.travel_seconds;
                TourStop {
                    at_seconds,
                    pose: place.pose(),
                }
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_a_unique_name_and_sits_where_it_should() {
        for (index, place) in PLACES.iter().enumerate() {
            assert!(
                PLACES
                    .iter()
                    .skip(index + 1)
                    .all(|other| other.name != place.name)
            );
            assert!((-90.0..=90.0).contains(&place.latitude_deg));
            assert!(place.height_m > 0.0);
        }
        // Everything below orbit is inside the built region's surroundings.
        for near in PLACES.iter().filter(|place| place.height_m < 100_000.0) {
            assert!((33.8..34.3).contains(&near.latitude_deg), "{}", near.name);
            assert!(
                (-118.8..-118.3).contains(&near.longitude_deg),
                "{}",
                near.name
            );
        }
        assert!(place(DEFAULT_PLACE).is_some());
        assert!(place("atlantis").is_none());
    }

    #[test]
    fn every_line_of_the_far_places_is_read() {
        let lines = FAR_PLACES
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'));
        let found = hospitals().len() - HOSPITALS.len() + police_stations().len()
            - POLICE_STATIONS.len()
            + rescue_stations().fire.len()
            - FIRE_STATIONS.len()
            + cab_stops().len()
            - CABS_GO_TO.len();
        assert_eq!(found, lines.count());
        let all = hospitals().into_iter().chain(police_stations());
        for refuge in all.chain(rescue_stations().fire) {
            let (north, east) = (
                refuge.place.latitude_rad.to_degrees(),
                refuge.place.longitude_rad.to_degrees(),
            );
            assert!((33.6..34.5).contains(&north), "{}", refuge.name);
            assert!((-119.0..-117.6).contains(&east), "{}", refuge.name);
        }
    }

    #[test]
    fn the_tour_starts_in_space_and_ends_at_the_last_place() {
        let tour = tour();
        assert_eq!(tour.duration_seconds(), 58.0);
        let start = tour.pose_at(0.0).unwrap();
        assert!(start.position.height_m > 10_000_000.0);
        let end = tour.pose_at(1_000.0).unwrap();
        assert!((end.position.height_m - 1_100.0).abs() < 1e-6);
    }
}
