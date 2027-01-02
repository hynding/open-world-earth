//! Walls, fences, hedges, and the poles and wires that carry power.
//!
//! The map's barriers run through gates and, where it is out by a metre or
//! two, along the edge of a road. They are cut there, so that nobody is shut
//! in and nothing stands in the traffic. The map has many poles and few of
//! the wires between them, so poles that stand in a row are wired up.

use super::{
    Cell, City, FINEST_LEVEL, LaidPoint, Metric, Plan, Position, Row, Shape, Way, cells,
    cut_at_tile_edges, inside, point, shape, simplify, tag, text,
};
use ow_built::{Barrier, BarrierKind, BuiltTile, Pole, PoleKind, RoadKind, RoadPoint};
use ow_geo::TileId;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

/// Barriers follow the ground in steps no longer than this, in metres.
const STEP_M: f64 = 6.0;
/// How finely a barrier is looked along for roads and gates, in metres.
const LOOK_M: f64 = 0.5;
/// How much room a barrier leaves beside a road, in metres, and how far from
/// the middle of a path.
const CLEAR_OF_ROAD_M: f64 = 0.4;
const CLEAR_OF_PATH_M: f64 = 1.3;
/// How far from the middle of a gate its opening goes, in metres, and how far
/// from a barrier a gate may be and still be in it.
const GATE_HALF_M: f64 = 1.8;
/// How far in from its farthest point a side of a ring reaches, in metres.
const SIDE_M: f64 = 0.5;
/// How near a pier's deck a barrier is that stands on it, in metres, and how
/// far above the ground a deck is at the least.
const DECK_WITHIN_M: f64 = 2.0;
const DECK_ABOVE_M: f32 = 0.5;
/// How high a fence on a pier's deck is where the map does not say, in
/// metres: as high as a rail to lean on.
const DECK_RAIL_M: f32 = 1.1;
/// The steepest a barrier goes up or down, as a share of its length.
const STEEPEST: f64 = 1.0;
/// The shortest piece of a barrier that is kept, in metres.
const SHORTEST_M: f64 = 1.0;
/// The lowest and highest a barrier may be said to be, in metres.
const HEIGHTS_M: (f32, f32) = (0.3, 6.0);
/// The same for a timber pole and for a tower.
const TIMBER_M: (f32, f32) = (6.0, 25.0);
const TOWER_M: (f32, f32) = (15.0, 90.0);
/// How near a corner of a line a pole stands to hold it up, in metres.
const HOLDS_M: f64 = 4.0;
/// How far apart the places on a barrier are that are looked at before a fire station, in metres.
const APRON_LOOKED_EVERY_M: f64 = 1.0;
/// The voltage from which a line without poles on the map is given towers.
const TOWERS_FROM_V: f64 = 100_000.0;
/// The nearest and farthest apart two poles are that are wired together, in
/// metres.
const SPAN_M: (f64, f64) = (12.0, 65.0);
/// The sharpest a row of poles turns at one of them, as the cosine of the
/// angle between the wires on either side: more than a right angle apart.
const TURN_COS: f64 = -0.3;

/// What the barriers and the power lines of a region are, as they are laid.
#[derive(Debug, Default)]
pub(super) struct Barriers {
    barriers: Vec<(BarrierKind, f32, Vec<LaidPoint>)>,
    poles: Vec<(Position, Pole)>,
    wires: Vec<Vec<(Position, f32)>>,
}

/// What an infrastructure row is of, if it is a barrier that is drawn.
fn barrier_kind(row: &Row) -> Option<BarrierKind> {
    Some(match text(row, "class")? {
        "wall" => BarrierKind::Wall,
        "retaining_wall" => BarrierKind::RetainingWall,
        "fence" => BarrierKind::Fence,
        "hedge" => BarrierKind::Hedge,
        "guard_rail" => BarrierKind::GuardRail,
        _ => return None,
    })
}

/// The height the source's notes on a row give, in metres. Feet are not used
/// in this source without their mark, and those with one are left out.
fn height_m(row: &Row, (low, high): (f32, f32)) -> Option<f32> {
    let said = tag(row, "height")?.trim().trim_end_matches('m').trim();
    let metres: f32 = said.parse().ok()?;
    metres.is_finite().then(|| metres.clamp(low, high))
}

/// How far a position is from the stretch between two others, in metres.
fn away_m(metric: &Metric, at: Position, a: Position, b: Position) -> f64 {
    let (p, a, b) = (metric.metres(at), metric.metres(a), metric.metres(b));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length2 = dx * dx + dy * dy;
    let share = if length2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - a.0 - dx * share).hypot(p.1 - a.1 - dy * share)
}

/// Points along a line no further apart than `step_m`, its own among them.
pub(super) fn stepped(metric: &Metric, line: &[Position], step_m: f64) -> Vec<Position> {
    let mut points: Vec<Position> = line.first().copied().into_iter().collect();
    for pair in line.windows(2) {
        let [a, b] = pair else { continue };
        let steps = (metric.distance_m(*a, *b) / step_m).ceil().max(1.0) as usize;
        points.extend((1..=steps).map(|step| {
            let share = step as f64 / steps as f64;
            (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share)
        }));
    }
    points
}

/// The parts of a line of points that `is_open` holds for none of.
pub(super) fn unbroken(
    points: Vec<Position>,
    is_open: impl Fn(Position) -> bool,
) -> Vec<Vec<Position>> {
    let mut parts: Vec<Vec<Position>> = vec![Vec::new()];
    for at in points {
        if !is_open(at) {
            if let Some(part) = parts.last_mut() {
                part.push(at);
            }
        } else if parts.last().is_some_and(|part| !part.is_empty()) {
            parts.push(Vec::new());
        }
    }
    parts.retain(|part| part.len() >= 2);
    parts
}

/// Where to leave a way in to what a barrier goes all round, if it does and
/// the map has no gate in it: in the middle of each of its four sides.
fn ways_in(metric: &Metric, line: &[Position]) -> Vec<Position> {
    if line.len() < 4 || line.first() != line.last() {
        return Vec::new();
    }
    let points = stepped(metric, line, LOOK_M);
    [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
        .into_iter()
        .filter_map(|(east, north)| {
            let out_m = |at: Position| {
                let at = metric.metres(at);
                at.0 * east + at.1 * north
            };
            let most_m = points.iter().map(|at| out_m(*at)).fold(f64::MIN, f64::max);
            let side: Vec<Position> = points
                .iter()
                .copied()
                .filter(|at| out_m(*at) > most_m - SIDE_M)
                .collect();
            // Not by their order: a ring may begin in the middle of a side.
            let many = side.len().max(1) as f64;
            let middle = side.iter().fold((0.0, 0.0), |sum, at| {
                (sum.0 + at.0 / many, sum.1 + at.1 / many)
            });
            side.into_iter().min_by(|a, b| {
                let away_m = |at| metric.distance_m(at, middle);
                away_m(*a).total_cmp(&away_m(*b))
            })
        })
        .collect()
}

/// The parts of a laid line between the places where it would go up or down
/// too steeply to be one, as from a pier to the beach.
fn level_runs(metric: &Metric, laid: Vec<LaidPoint>) -> Vec<Vec<LaidPoint>> {
    let mut runs: Vec<Vec<LaidPoint>> = vec![Vec::new()];
    for point in laid {
        let is_steep = runs.last().and_then(|run| run.last()).is_some_and(|last| {
            let up_m = f64::from((point.height_m - last.height_m).abs());
            up_m > metric.distance_m(last.at, point.at) * STEEPEST
        });
        if is_steep {
            runs.push(Vec::new());
        }
        if let Some(run) = runs.last_mut() {
            run.push(point);
        }
    }
    runs.retain(|run| run.len() >= 2);
    runs
}

/// How far from the middle of a road a barrier keeps, in metres.
fn clear_of_m(way: &Way) -> f64 {
    match way.kind {
        RoadKind::Path => CLEAR_OF_PATH_M,
        _ => f64::from(way.width_m) * 0.5 + CLEAR_OF_ROAD_M,
    }
}

/// What may be in the way at a place, by the cell of the map it is in: a
/// region has too many roads and buildings to go through them all each time.
#[derive(Debug)]
pub(super) struct Near {
    /// Stretches of road, as the number of the road and of the stretch.
    pub(super) roads: HashMap<Cell, Vec<(usize, usize)>>,
    /// Numbers of buildings.
    pub(super) buildings: HashMap<Cell, Vec<usize>>,
}

impl Near {
    fn roads(&self, at: Position) -> impl Iterator<Item = (usize, usize)> + '_ {
        cells(&[at, at])
            .filter_map(|cell| self.roads.get(&cell))
            .flatten()
            .copied()
    }

    pub(super) fn buildings(&self, at: Position) -> impl Iterator<Item = usize> + '_ {
        cells(&[at, at])
            .filter_map(|cell| self.buildings.get(&cell))
            .flatten()
            .copied()
    }
}

impl Near {
    /// The stretches of road and the buildings that may be in a box, each once and in order.
    pub(super) fn within(&self, corners: [Position; 2]) -> (Vec<(usize, usize)>, Vec<usize>) {
        let (mut roads, mut buildings) = (Vec::new(), Vec::new());
        for cell in cells(&corners) {
            roads.extend(self.roads.get(&cell).into_iter().flatten().copied());
            buildings.extend(self.buildings.get(&cell).into_iter().flatten().copied());
        }
        roads.sort_unstable();
        roads.dedup();
        buildings.sort_unstable();
        buildings.dedup();
        (roads, buildings)
    }
}

/// What is near, as it was when there were so many roads and so many buildings.
pub(super) type LastNear = Mutex<Option<([usize; 2], Arc<Near>)>>;

impl City<'_> {
    /// What is near, looked up once for as long as no road and no building is added.
    pub(super) fn near(&self) -> Arc<Near> {
        let many = [self.ways.len(), self.buildings.len()];
        let mut last = self
            .last_near
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((_, near)) = last.as_ref().filter(|(then, _)| *then == many) {
            return near.clone();
        }
        let near = Arc::new(self.what_is_near());
        *last = Some((many, near.clone()));
        near
    }

    fn what_is_near(&self) -> Near {
        let mut near = Near {
            roads: HashMap::new(),
            buildings: self.buildings_by_cell(),
        };
        for (index, way) in self.ways.iter().enumerate() {
            let clear_m = clear_of_m(way);
            let (east, north) = (
                clear_m / self.metric.east_m_per_degree,
                clear_m / super::METRES_PER_DEGREE,
            );
            for (number, pair) in way.points.windows(2).enumerate() {
                let &[a, b] = pair else { continue };
                let low = (a.0.min(b.0) - east, a.1.min(b.1) - north);
                let high = (a.0.max(b.0) + east, a.1.max(b.1) + north);
                for cell in cells(&[low, high]) {
                    near.roads.entry(cell).or_default().push((index, number));
                }
            }
        }
        near
    }

    /// The numbers of the buildings that are in each cell of the map.
    pub(super) fn buildings_by_cell(&self) -> HashMap<Cell, Vec<usize>> {
        let mut near: HashMap<Cell, Vec<usize>> = HashMap::new();
        for (index, sited) in self.buildings.iter().enumerate() {
            let corners = &sited.building.footprint;
            let low = corners.iter().fold((f64::MAX, f64::MAX), |low, at| {
                (low.0.min(at.longitude_deg), low.1.min(at.latitude_deg))
            });
            let high = corners.iter().fold((f64::MIN, f64::MIN), |high, at| {
                (high.0.max(at.longitude_deg), high.1.max(at.latitude_deg))
            });
            if low.0 <= high.0 {
                for cell in cells(&[low, high]) {
                    near.entry(cell).or_default().push(index);
                }
            }
        }
        near
    }

    /// Adds barriers, poles and wires from infrastructure rows. Call after
    /// the buildings and the roads, which they keep clear of.
    pub fn add_barriers(&mut self, rows: &[Row]) {
        let gates: Vec<Position> = rows
            .iter()
            .filter(|row| {
                matches!(
                    text(row, "class"),
                    Some("gate" | "lift_gate" | "swing_gate" | "entrance")
                )
            })
            .filter_map(|row| match shape(row) {
                Some(Shape::Point(at)) => Some(at),
                _ => None,
            })
            .collect();
        let near = self.near();
        for row in rows {
            let Some(kind) = barrier_kind(row) else {
                continue;
            };
            let lines = match shape(row) {
                Some(Shape::Lines(lines)) => lines,
                Some(Shape::Areas(areas)) => areas.into_iter().flatten().collect(),
                _ => continue,
            };
            let said_m = height_m(row, HEIGHTS_M);
            for line in lines {
                for part in self.in_the_open(&line, &gates, &near) {
                    let on_deck = part.iter().any(|at| self.foot_m(*at) > self.ground_m(*at));
                    let high_m = said_m.unwrap_or(match kind {
                        BarrierKind::Fence if on_deck => DECK_RAIL_M,
                        _ => kind.usual_height_m() as f32,
                    });
                    self.put_up(kind, high_m, &part);
                }
            }
        }
        self.add_garden_fences(&near);
        self.summary.barriers = self.lines.barriers.len();
        self.add_power(rows, &near);
    }

    /// Leaves out the pieces of barriers before the bays of fire stations. Call after the places
    /// are added.
    pub fn clear_aprons(&mut self) {
        let aprons = self.aprons();
        let is_on_one = |from: Position, to: Position| {
            let steps = (self.metric.distance_m(from, to) / APRON_LOOKED_EVERY_M).ceil();
            let steps = (steps as u32).max(1);
            (0..=steps).any(|step| {
                let share = f64::from(step) / f64::from(steps);
                let at = (
                    from.0 + (to.0 - from.0) * share,
                    from.1 + (to.1 - from.1) * share,
                );
                aprons.iter().any(|apron| inside(apron, at))
            })
        };
        let mut kept = Vec::with_capacity(self.lines.barriers.len());
        for (kind, high_m, laid) in std::mem::take(&mut self.lines.barriers) {
            let is_clear = |pair: &[LaidPoint]| match pair {
                [a, b] => !is_on_one(a.at, b.at),
                _ => true,
            };
            if laid.windows(2).all(is_clear) {
                kept.push((kind, high_m, laid));
                continue;
            }
            let mut run: Vec<LaidPoint> = Vec::new();
            for point in laid {
                if let Some(last) = run.last()
                    && is_on_one(last.at, point.at)
                {
                    kept.push((kind, high_m, std::mem::take(&mut run)));
                }
                run.push(point);
            }
            kept.push((kind, high_m, run));
        }
        kept.retain(|(_, _, laid)| laid.len() >= 2);
        self.lines.barriers = kept;
        self.summary.barriers = self.lines.barriers.len();
    }

    /// Puts up a barrier along a line, on the ground under it.
    pub(super) fn put_up(&mut self, kind: BarrierKind, high_m: f32, line: &[Position]) {
        let laid = stepped(&self.metric, &simplify(&self.metric, line, 0.1), STEP_M)
            .into_iter()
            .map(|at| LaidPoint {
                at,
                height_m: self.foot_m(at),
                on_bridge: false,
            })
            .collect();
        for laid in level_runs(&self.metric, laid) {
            self.lines.barriers.push((kind, high_m, laid));
        }
    }

    /// The ends of each stretch of the barriers that run through a part of the plan, in metres:
    /// its west and east edge, then its south and north one.
    pub(super) fn barriers_in(
        &self,
        ((west, east), (south, north)): (Plan, Plan),
    ) -> Vec<(Plan, Plan)> {
        let low = self.metric.position((west, south));
        let high = self.metric.position((east, north));
        let is_in = |laid: &LaidPoint| {
            (low.0..=high.0).contains(&laid.at.0) && (low.1..=high.1).contains(&laid.at.1)
        };
        let lines = self.lines.barriers.iter().map(|(.., line)| line);
        let stretches = lines.flat_map(|line| line.iter().zip(line.iter().skip(1)));
        stretches
            .filter(|(a, b)| is_in(a) || is_in(b))
            .map(|(a, b)| (self.metric.metres(a.at), self.metric.metres(b.at)))
            .collect()
    }

    /// How high a barrier's foot is, in metres. One along the edge of a pier
    /// is on its deck, though the map may have it a little outside.
    fn foot_m(&self, at: Position) -> f32 {
        let ground_m = self.standing_m(at);
        let (east, north) = (
            DECK_WITHIN_M / self.metric.east_m_per_degree,
            DECK_WITHIN_M / super::METRES_PER_DEGREE,
        );
        [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
            .into_iter()
            .map(|way| (at.0 + way.0 * east, at.1 + way.1 * north))
            .filter(|beside| self.standing_m(*beside) > self.ground_m(*beside) + DECK_ABOVE_M)
            .map(|beside| self.standing_m(beside))
            .fold(ground_m, f32::max)
    }

    /// The parts of a barrier that are inside the region and clear of roads
    /// and gates.
    fn in_the_open(
        &self,
        line: &[Position],
        gates: &[Position],
        near: &Near,
    ) -> Vec<Vec<Position>> {
        // The box about the barrier, as much wider as half a gate.
        let (east, north) = (
            GATE_HALF_M / self.metric.east_m_per_degree,
            GATE_HALF_M / super::METRES_PER_DEGREE,
        );
        let low = line.iter().fold((f64::MAX, f64::MAX), |low, p| {
            (low.0.min(p.0 - east), low.1.min(p.1 - north))
        });
        let high = line.iter().fold((f64::MIN, f64::MIN), |high, p| {
            (high.0.max(p.0 + east), high.1.max(p.1 + north))
        });
        let mut gates: Vec<Position> = gates
            .iter()
            .filter(|gate| gate.0 > low.0 && gate.0 < high.0 && gate.1 > low.1 && gate.1 < high.1)
            .copied()
            .collect();
        if gates.is_empty() {
            gates = ways_in(&self.metric, line);
        }
        let is_open = |at: Position| {
            !self.within(at)
                || gates
                    .iter()
                    .any(|gate| self.metric.distance_m(*gate, at) < GATE_HALF_M)
                || near.roads(at).any(|(index, number)| {
                    self.ways.get(index).is_some_and(|way| {
                        !way.is_bridge(number)
                            && self.away_from_m(at, way, number) < clear_of_m(way)
                    })
                })
        };
        unbroken(stepped(&self.metric, line, LOOK_M), is_open)
            .into_iter()
            .filter(|part| self.length_m(part) >= SHORTEST_M)
            .collect()
    }

    fn pole(&self, kind: PoleKind, at: Position, said_m: Option<f32>) -> (Position, Pole) {
        let pole = Pole {
            kind,
            point: point(at),
            base_m: self.ground_m(at),
            height_m: said_m.unwrap_or(kind.usual_height_m() as f32),
        };
        (at, pole)
    }

    /// Whether a pole may stand somewhere: in the region, and neither in a
    /// road nor in a building.
    fn has_room(&self, at: Position, near: &Near) -> bool {
        self.within(at)
            && !near.roads(at).any(|(index, number)| {
                self.ways.get(index).is_some_and(|way| {
                    way.kind != RoadKind::Path
                        && self.away_from_m(at, way, number) < f64::from(way.width_m) * 0.5
                })
            })
            && !near.buildings(at).any(|index| {
                self.buildings.get(index).is_some_and(|sited| {
                    let ring: Vec<Position> = sited
                        .building
                        .footprint
                        .iter()
                        .map(|corner| (corner.longitude_deg, corner.latitude_deg))
                        .collect();
                    self.metric.distance_m(sited.centre, at) < sited.area_m2.sqrt() * 4.0
                        && inside(&ring, at)
                })
            })
    }

    /// How far a place is from a stretch of a road, in metres.
    pub(super) fn away_from_m(&self, at: Position, way: &Way, number: usize) -> f64 {
        match way.points.get(number..number + 2) {
            Some(&[a, b]) => away_m(&self.metric, at, a, b),
            _ => f64::MAX,
        }
    }

    fn add_power(&mut self, rows: &[Row], near: &Near) {
        for row in rows {
            let (kind, heights) = match text(row, "class") {
                Some("power_pole") => (PoleKind::Timber, TIMBER_M),
                Some("power_tower") => (PoleKind::Tower, TOWER_M),
                _ => continue,
            };
            if let Some(Shape::Point(at)) = shape(row)
                && self.has_room(at, near)
            {
                let pole = self.pole(kind, at, height_m(row, heights));
                self.lines.poles.push(pole);
            }
        }
        for row in rows {
            let Some("power_line" | "minor_line") = text(row, "class") else {
                continue;
            };
            let Some(Shape::Lines(lines)) = shape(row) else {
                continue;
            };
            let volts = tag(row, "voltage")
                .and_then(|text| text.split(';').next())
                .and_then(|text| text.trim().parse::<f64>().ok());
            for line in lines {
                self.hang(
                    &line,
                    volts.is_some_and(|volts| volts >= TOWERS_FROM_V),
                    near,
                );
            }
        }
        self.wire_up();
        self.summary.poles = self.lines.poles.len();
        self.summary.wires = self.lines.wires.len();
    }

    /// Hangs a wire of the map from the poles at its corners, and puts up a
    /// pole at each that has none.
    fn hang(&mut self, line: &[Position], high_voltage: bool, near: &Near) {
        let mut wire: Vec<(Position, f32)> = Vec::new();
        for corner in line {
            let known = self
                .lines
                .poles
                .iter()
                .find(|(at, _)| self.metric.distance_m(*at, *corner) < HOLDS_M)
                .copied();
            let pole = known.or_else(|| {
                let kind = if high_voltage {
                    PoleKind::Tower
                } else {
                    PoleKind::Timber
                };
                let pole = self
                    .has_room(*corner, near)
                    .then(|| self.pole(kind, *corner, None))?;
                self.lines.poles.push(pole);
                Some(pole)
            });
            match pole {
                Some((at, pole)) => {
                    let hung_m = pole.kind.wires_at_m(f64::from(pole.height_m)) as f32;
                    wire.push((at, pole.base_m + hung_m));
                }
                // A corner outside the region or over a roof: the wire ends.
                None => self.end_wire(&mut wire),
            }
        }
        self.end_wire(&mut wire);
    }

    fn end_wire(&mut self, wire: &mut Vec<(Position, f32)>) {
        let wire = std::mem::take(wire);
        if wire.len() >= 2 {
            self.lines.wires.push(wire);
        }
    }

    /// Wires up the timber poles that no wire of the map comes to, each to at
    /// most two others and the nearest first.
    fn wire_up(&mut self) {
        let bare: Vec<(Position, Pole)> = self
            .lines
            .poles
            .iter()
            .filter(|(at, pole)| {
                pole.kind == PoleKind::Timber
                    && !self
                        .lines
                        .wires
                        .iter()
                        .flatten()
                        .any(|(there, _)| there == at)
            })
            .copied()
            .collect();
        let mut spans: Vec<(f64, usize, usize)> = Vec::new();
        for (a, (from, _)) in bare.iter().enumerate() {
            for (b, (to, _)) in bare.iter().enumerate().skip(a + 1) {
                let span_m = self.metric.distance_m(*from, *to);
                if (SPAN_M.0..SPAN_M.1).contains(&span_m) {
                    spans.push((span_m, a, b));
                }
            }
        }
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The ways its wires leave each pole.
        let mut leaving: Vec<Vec<(f64, f64)>> = vec![Vec::new(); bare.len()];
        for (span_m, a, b) in spans {
            let (Some(from), Some(to)) = (bare.get(a), bare.get(b)) else {
                continue;
            };
            let (p, q) = (self.metric.metres(from.0), self.metric.metres(to.0));
            let way = ((q.0 - p.0) / span_m, (q.1 - p.1) / span_m);
            let fits = |pole: usize, way: (f64, f64)| {
                leaving.get(pole).is_some_and(|known| {
                    known.len() < 2
                        && known
                            .iter()
                            .all(|other| other.0 * way.0 + other.1 * way.1 < TURN_COS)
                })
            };
            if !fits(a, way) || !fits(b, (-way.0, -way.1)) {
                continue;
            }
            for (pole, way) in [(a, way), (b, (-way.0, -way.1))] {
                if let Some(known) = leaving.get_mut(pole) {
                    known.push(way);
                }
            }
            let hung = |(at, pole): &(Position, Pole)| {
                let up_m = pole.kind.wires_at_m(f64::from(pole.height_m)) as f32;
                (*at, pole.base_m + up_m)
            };
            self.lines.wires.push(vec![hung(from), hung(to)]);
        }
    }

    /// Puts the barriers, poles and wires into the finest tiles.
    pub(super) fn lay_barriers(
        &self,
        tiles: &mut BTreeMap<TileId, BuiltTile>,
        tile_of: &dyn Fn(Position) -> TileId,
    ) {
        let tile_degrees = 180.0 / f64::from(1_u32 << FINEST_LEVEL);
        let half_way = |a: Position, b: Position| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        for (kind, high_m, laid) in &self.lines.barriers {
            for piece in cut_at_tile_edges(laid, tile_degrees) {
                let [first, second, ..] = piece.as_slice() else {
                    continue;
                };
                if let Some(tile) = tiles.get_mut(&tile_of(half_way(first.at, second.at))) {
                    tile.barriers.push(Barrier {
                        kind: *kind,
                        points: piece
                            .iter()
                            .map(|laid| RoadPoint {
                                point: point(laid.at),
                                height_m: laid.height_m,
                            })
                            .collect(),
                        height_m: *high_m,
                    });
                }
            }
        }
        for (at, pole) in &self.lines.poles {
            if let Some(tile) = tiles.get_mut(&tile_of(*at)) {
                tile.poles.push(*pole);
            }
        }
        // A span goes with the tile its middle is in.
        for wire in &self.lines.wires {
            for pair in wire.windows(2) {
                let [a, b] = pair else { continue };
                if let Some(tile) = tiles.get_mut(&tile_of(half_way(a.0, b.0))) {
                    let held = |(at, height_m): &(Position, f32)| RoadPoint {
                        point: point(*at),
                        height_m: *height_m,
                    };
                    tile.wires.push(vec![held(a), held(b)]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_broken_where_it_is_open_and_nowhere_else() {
        let metric = Metric::at((-118.5, 34.0));
        let east = |metres: f64| (-118.5 + metres / metric.east_m_per_degree, 34.0);
        let points = stepped(&metric, &[east(0.0), east(19.8)], LOOK_M);
        assert_eq!(points.len(), 41);
        let gate = east(8.0);
        let parts = unbroken(points, |at| metric.distance_m(gate, at) < GATE_HALF_M);
        assert_eq!(parts.len(), 2);
        let ends: Vec<f64> = parts
            .iter()
            .flat_map(|part| [part[0], part[part.len() - 1]])
            .map(|at| metric.metres(at).0)
            .collect();
        for (end, wanted) in ends.iter().zip([0.0, 6.0, 10.0, 19.8]) {
            assert!((end - wanted).abs() < 0.3, "{ends:?}");
        }
    }

    #[test]
    fn a_ring_with_no_gate_is_left_open_and_a_line_is_not() {
        let metric = Metric::at((-118.5, 34.0));
        let at = |east: f64, north: f64| {
            (
                -118.5 + east / metric.east_m_per_degree,
                34.0 + north / super::super::METRES_PER_DEGREE,
            )
        };
        let ring = [
            at(0.0, 0.0),
            at(20.0, 0.0),
            at(20.0, 10.0),
            at(0.0, 10.0),
            at(0.0, 0.0),
        ];
        let ways = ways_in(&metric, &ring);
        for wanted in [at(20.0, 5.0), at(10.0, 10.0), at(10.0, 0.0)] {
            assert!(
                ways.iter().any(|way| metric.distance_m(*way, wanted) < 1.5),
                "{ways:?}"
            );
        }
        assert_eq!(ways.len(), 4);
        assert!(ways_in(&metric, &ring[..4]).is_empty());
    }

    #[test]
    fn a_barrier_is_broken_where_it_would_go_down_a_cliff() {
        let metric = Metric::at((-118.5, 34.0));
        let laid = |heights: &[f32]| {
            let points = heights
                .iter()
                .enumerate()
                .map(|(step, height_m)| LaidPoint {
                    at: (-118.5 + step as f64 * 5.0 / metric.east_m_per_degree, 34.0),
                    height_m: *height_m,
                    on_bridge: false,
                });
            let runs = level_runs(&metric, points.collect());
            runs.iter().map(Vec::len).collect::<Vec<_>>()
        };
        assert_eq!(laid(&[7.5, 7.5, 7.5, 0.0, 0.5]), [3, 2]);
        assert_eq!(laid(&[1.0, 4.0, 7.0]), [3]);
    }

    #[test]
    fn a_place_beside_a_stretch_is_as_far_as_it_is_from_the_nearest_of_it() {
        let metric = Metric::at((-118.5, 34.0));
        let at = |east: f64, north: f64| {
            (
                -118.5 + east / metric.east_m_per_degree,
                34.0 + north / super::super::METRES_PER_DEGREE,
            )
        };
        let far = |p: Position| away_m(&metric, p, at(0.0, 0.0), at(10.0, 0.0));
        assert!((far(at(5.0, 3.0)) - 3.0).abs() < 1e-6);
        assert!((far(at(13.0, 4.0)) - 5.0).abs() < 1e-6);
    }
}
