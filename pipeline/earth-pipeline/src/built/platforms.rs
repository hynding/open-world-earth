//! Platforms beside the tracks of trams: the slab people wait on, the steps
//! up to it and the roof over its middle.

use super::trams::Berth;
use super::{City, METRES_PER_DEGREE, Position, Sited, area_m2, centre, inside, point};
use ow_built::{Building, RoadKind, Roof};

/// How far down the sides of a platform go below the track, in metres, so
/// that they meet the ground beside it.
const FOOT_M: f64 = 0.6;
/// How high a track is above the ground when its platforms stand on piles,
/// in metres.
const ON_PILES_FROM_M: f64 = 2.5;
/// A step up to a platform: how high and how deep it is, in metres.
const STEP_M: (f64, f64) = (0.25, 0.4);
/// The narrowest and widest a stair to a platform is, in metres.
const STAIR_WIDE_M: (f64, f64) = (1.4, 2.4);
/// The most steps a stair has: one that would need more is not made.
const STEPS_MOST: usize = 48;
/// How near its end the corners of a platform's end are, in metres.
const END_WITHIN_M: f64 = 2.0;
/// The room a stair leaves beside a road, in metres.
const STAIR_CLEAR_M: f64 = 0.3;
/// How far from an end of a platform what might be in the way of its stair
/// is looked for, in metres.
const STAIR_LOOKS_M: f64 = 30.0;
/// The length and width of the roof over the middle of a platform, as shares
/// of the platform's, and how high it is above it and how thick, in metres.
const SHELTER: (f64, f64, f32, f32) = (0.4, 0.7, 2.8, 0.14);
/// Concrete, as sRGB.
const CONCRETE: [u8; 3] = [168, 166, 160];
/// The top of a platform and of its steps, as sRGB.
const PAVING: [u8; 3] = [182, 180, 172];
/// The roof over one, as sRGB.
const SHELTER_COLOR: [u8; 3] = [96, 112, 120];

/// A place on the plan, in metres east and north.
pub(super) type Plan = (f64, f64);

/// A platform laid out along its track.
struct Laid {
    middle: Plan,
    /// The way the track goes there, one metre long.
    way: Plan,
    /// Its corners, in metres along that way and to the left of it from the
    /// middle.
    corners: Vec<Plan>,
    /// The height of its top, in metres.
    top_m: f64,
}

impl Laid {
    /// The corners of a box between two distances along the track and two to
    /// the left of it, counter-clockwise.
    fn corners_of(&self, along: (f64, f64), left: (f64, f64)) -> [Plan; 4] {
        [
            self.at(along.0, left.0),
            self.at(along.1, left.0),
            self.at(along.1, left.1),
            self.at(along.0, left.1),
        ]
    }

    /// The place so many metres along the track and to the left of it.
    fn at(&self, along_m: f64, left_m: f64) -> Plan {
        let (east, north) = self.way;
        (
            self.middle.0 + east * along_m - north * left_m,
            self.middle.1 + north * along_m + east * left_m,
        )
    }

    /// The least and the most of something of its corners.
    fn range(corners: impl Iterator<Item = f64>) -> (f64, f64) {
        corners.fold((f64::INFINITY, f64::NEG_INFINITY), |known, m| {
            (known.0.min(m), known.1.max(m))
        })
    }
}

impl City<'_> {
    /// The place on the map of one given in metres.
    fn position(&self, at: Plan) -> Position {
        (
            self.metric.origin.0 + at.0 / self.metric.east_m_per_degree,
            self.metric.origin.1 + at.1 / METRES_PER_DEGREE,
        )
    }

    /// A platform with an outline beside a track `track_m` metres high that
    /// goes a way there, one metre long, and its steps and roof. `tracks`
    /// are all those that the same trams or trains run on.
    pub(super) fn platform(
        &self,
        ring: &[Position],
        (track_m, way): (f64, Plan),
        (tracks, berth): (&[Vec<Position>], Berth),
    ) -> Vec<Sited> {
        let middle = centre(ring);
        let from = self.metric.metres(middle);
        let corners: Vec<Plan> = ring.iter().map(|at| self.metric.metres(*at)).collect();
        let laid = Laid {
            middle: from,
            way,
            corners: corners
                .iter()
                .map(|at| (at.0 - from.0, at.1 - from.1))
                .map(|(east, north)| (east * way.0 + north * way.1, north * way.0 - east * way.1))
                .collect(),
            top_m: track_m + berth.above_m,
        };
        let base_m = track_m - FOOT_M;
        let mut slab = self.slab(
            &corners,
            (base_m, FOOT_M + berth.above_m),
            [CONCRETE, PAVING],
        );
        let above_m = track_m - f64::from(self.ground_m(middle));
        if above_m > ON_PILES_FROM_M {
            slab.building.roof_height_m = (above_m - FOOT_M) as f32;
        }
        let stairs = [1.0, -1.0].map(|onward| self.stair(&laid, onward, (tracks, berth)));
        let mut made = vec![slab, self.shelter(&laid)];
        made.extend(stairs.into_iter().flatten().flatten());
        made
    }

    /// A flat-topped thing with its corners, its base and its height given
    /// in metres.
    fn slab(&self, corners: &[Plan], (base_m, height_m): (f64, f64), color: [[u8; 3]; 2]) -> Sited {
        let ring: Vec<Position> = corners.iter().map(|at| self.position(*at)).collect();
        let [wall_color, roof_color] = color;
        Sited {
            area_m2: area_m2(&self.metric, &ring),
            centre: centre(&ring),
            is_measured: false,
            building: Building {
                footprint: ring.iter().map(|at| point(*at)).collect(),
                base_m: base_m as f32,
                height_m: height_m as f32,
                roof: Roof::Deck,
                roof_height_m: 0.0,
                wall_color,
                roof_color,
                purpose: ow_built::Purpose::Other,
                style: ow_built::Style::Plain,
                ground_m: Vec::new(),
                courts: Vec::new(),
                stilts: None,
            },
            round: super::courts::Round::default(),
        }
    }

    /// The roof over the middle of a platform, on its posts.
    fn shelter(&self, platform: &Laid) -> Sited {
        let shrink = |(low, high): (f64, f64), share: f64| {
            let (middle, half) = ((low + high) * 0.5, (high - low) * 0.5 * share);
            (middle - half, middle + half)
        };
        let along = Laid::range(platform.corners.iter().map(|corner| corner.0));
        let left = Laid::range(platform.corners.iter().map(|corner| corner.1));
        let corners = platform.corners_of(shrink(along, SHELTER.0), shrink(left, SHELTER.1));
        let base_m = platform.top_m + f64::from(SHELTER.2);
        let high_m = f64::from(SHELTER.3);
        let mut roof = self.slab(&corners, (base_m, high_m), [SHELTER_COLOR; 2]);
        roof.building.roof_height_m = SHELTER.2;
        roof
    }

    /// The steps from one end of a platform down to the ground, going on the
    /// way the track goes or, with `onward` less than nothing, the other way.
    /// `None` if something is in the way.
    fn stair(
        &self,
        platform: &Laid,
        onward: f64,
        (tracks, berth): (&[Vec<Position>], Berth),
    ) -> Option<Vec<Sited>> {
        let (_, end_m) = Laid::range(platform.corners.iter().map(|corner| corner.0 * onward));
        let at_end = platform
            .corners
            .iter()
            .filter(|corner| corner.0 * onward > end_m - END_WITHIN_M)
            .map(|corner| corner.1);
        let (low_m, high_m) = Laid::range(at_end);
        let half_m = (high_m - low_m).clamp(STAIR_WIDE_M.0, STAIR_WIDE_M.1) * 0.5;
        let middle_m = (low_m + high_m) * 0.5;
        let from = platform.at(end_m * onward, middle_m);
        let off_m = |line: &[Position], at: Plan| {
            self.nearest_on(line, at)
                .map_or(f64::INFINITY, |(_, off)| off.0.hypot(off.1))
        };
        // The roads and buildings about there.
        let mut roads: Vec<(f64, [Position; 2])> = Vec::new();
        for way in &self.ways {
            if matches!(way.kind, RoadKind::Rail | RoadKind::Path) {
                continue;
            }
            let half_m = f64::from(way.width_m) * 0.5;
            for (index, pair) in way.points.windows(2).enumerate() {
                let &[a, b] = pair else { continue };
                if !way.is_bridge(index) && off_m(pair, from) < STAIR_LOOKS_M + half_m {
                    roads.push((half_m, [a, b]));
                }
            }
        }
        let outlines: Vec<Vec<Position>> = self
            .buildings
            .iter()
            .filter(|sited| {
                let at = self.metric.metres(sited.centre);
                let reach_m = STAIR_LOOKS_M + sited.area_m2.sqrt() * 2.0;
                (at.0 - from.0).hypot(at.1 - from.1) < reach_m
            })
            .map(|sited| {
                let footprint = sited.building.footprint.iter();
                footprint
                    .map(|at| (at.longitude_deg, at.latitude_deg))
                    .collect()
            })
            .collect();
        let is_clear = |at: Plan| {
            roads
                .iter()
                .all(|(half_m, pair)| off_m(pair, at) > half_m + STAIR_CLEAR_M)
                && tracks
                    .iter()
                    .all(|line| off_m(line, at) > berth.clear_m - 0.05)
                && !outlines.iter().any(|ring| inside(ring, self.position(at)))
        };
        let mut steps = Vec::new();
        for step in 0..STEPS_MOST {
            let near_m = end_m + step as f64 * STEP_M.1;
            let ends = [near_m * onward, (near_m + STEP_M.1) * onward];
            let along = Laid::range(ends.into_iter());
            let corners = platform.corners_of(along, (middle_m - half_m, middle_m + half_m));
            let ground = corners.map(|at| f64::from(self.ground_m(self.position(at))));
            let (ground_m, _) = Laid::range(ground.into_iter());
            let top_m = platform.top_m - (step + 1) as f64 * STEP_M.0;
            if top_m < ground_m + STEP_M.0 * 0.5 {
                return Some(steps);
            }
            if !corners.iter().all(|at| is_clear(*at)) {
                return None;
            }
            let base_m = ground_m - STEP_M.0;
            steps.push(self.slab(&corners, (base_m, top_m - base_m), [CONCRETE, PAVING]));
        }
        None
    }
}
