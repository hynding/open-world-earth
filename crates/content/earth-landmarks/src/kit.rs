//! What the landmarks are built with: colours, walls, windows and arches.
//!
//! A [`Kit`] gathers pieces. Sizes are in metres. A model has Y up from the
//! ground and its front looks along -Z, with +X on the right of someone
//! looking out from the front.

use ow_assembly::{Assembly, Connection, Part, Piece, PieceShape};
use ow_destruction::Material;
use ow_math::{Quat, Vec3};
use ow_runtime::{LandmarkModel, Room, RoomLight};
use std::f32::consts::{FRAC_PI_2, TAU};

/// The light of a lit window, in candela per square metre: a warm room
/// behind glass.
const WINDOW_LIGHT: [f32; 3] = [3.2, 2.4, 1.15];
/// Window glass by day.
const GLASS: [f32; 4] = [0.035, 0.05, 0.065, 1.0];
/// The same glass seen from indoors, with some daylight or a street lamp
/// behind it.
const GLASS_INDOORS: [f32; 4] = [0.16, 0.23, 0.30, 1.0];
/// How far window glass and its frame stand out from a wall, in metres.
const GLASS_OUT_M: f32 = 0.06;
const FRAME_OUT_M: f32 = 0.03;

/// A colour given as sRGB red, green and blue, 0 to 255, as the pieces
/// take it.
pub(crate) fn paint(srgb: [u8; 3]) -> [f32; 4] {
    let linear = |channel: u8| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    [linear(srgb[0]), linear(srgb[1]), linear(srgb[2]), 1.0]
}

/// Pieces being put together.
#[derive(Debug, Default)]
pub(crate) struct Kit {
    pieces: Vec<Piece>,
}

impl Kit {
    /// Adds one piece.
    pub(crate) fn add(&mut self, piece: Piece) {
        self.pieces.push(piece);
    }

    /// Adds pieces made elsewhere, turned and then moved.
    pub(crate) fn add_all(
        &mut self,
        pieces: impl IntoIterator<Item = Piece>,
        by: Vec3,
        turned: Quat,
    ) {
        self.pieces
            .extend(pieces.into_iter().map(|piece| piece.carried(by, turned)));
    }

    /// A box between two values along each axis.
    pub(crate) fn slab(&mut self, x: [f32; 2], y: [f32; 2], z: [f32; 2], color: [f32; 4]) {
        self.shape(PieceShape::Box, x, y, z, color);
    }

    /// A box with a room left out of it: what of the box is under, over,
    /// beside, before and behind the room.
    pub(crate) fn slab_round(
        &mut self,
        x: [f32; 2],
        y: [f32; 2],
        z: [f32; 2],
        room: &Hollow,
        color: [f32; 4],
    ) {
        let within = |outer: [f32; 2], inner: [f32; 2]| {
            [
                inner[0].clamp(outer[0], outer[1]),
                inner[1].clamp(outer[0], outer[1]),
            ]
        };
        let (rx, ry, rz) = (within(x, room.x), within(y, room.y), within(z, room.z));
        for (x, y, z) in [
            (x, [y[0], ry[0]], z),
            (x, [ry[1], y[1]], z),
            ([x[0], rx[0]], ry, z),
            ([rx[1], x[1]], ry, z),
            (rx, ry, [z[0], rz[0]]),
            (rx, ry, [rz[1], z[1]]),
        ] {
            if x[0] < x[1] && y[0] < y[1] && z[0] < z[1] {
                self.slab(x, y, z, color);
            }
        }
    }

    /// Any shape, filling the space between two values along each axis.
    pub(crate) fn shape(
        &mut self,
        shape: PieceShape,
        x: [f32; 2],
        y: [f32; 2],
        z: [f32; 2],
        color: [f32; 4],
    ) {
        let middle = Vec3::new(x[0] + x[1], y[0] + y[1], z[0] + z[1]) * 0.5;
        let size = Vec3::new(x[1] - x[0], y[1] - y[0], z[1] - z[0]).abs();
        self.add(Piece::new(shape, middle, size, color));
    }

    /// An upright post, round, `wide` metres across.
    pub(crate) fn post(&mut self, at: Vec3, high: f32, wide: f32, color: [f32; 4]) {
        self.add(Piece::drum(
            at + Vec3::Y * (high * 0.5),
            Vec3::new(wide, high, wide),
            1.0,
            color,
        ));
    }

    /// An upright shape with flat sides, `wide` metres across, standing at
    /// a place.
    pub(crate) fn prism(
        &mut self,
        sides: u8,
        at: Vec3,
        wide: f32,
        high: f32,
        top: f32,
        color: [f32; 4],
    ) {
        self.add(Piece::new(
            PieceShape::Prism { sides, top },
            at + Vec3::Y * (high * 0.5),
            Vec3::new(wide, high, wide),
            color,
        ));
    }

    /// A dome standing at a place.
    pub(crate) fn dome(&mut self, at: Vec3, wide: f32, high: f32, color: [f32; 4]) {
        self.add(Piece::new(
            PieceShape::Dome,
            at + Vec3::Y * (high * 0.5),
            Vec3::new(wide, high, wide),
            color,
        ));
    }

    /// A roof of two slopes, or of four where `ridge` is under 1, over a space between two
    /// values along each axis. Its ridge runs along the longer of its two sides.
    pub(crate) fn roof(
        &mut self,
        x: [f32; 2],
        y: [f32; 2],
        z: [f32; 2],
        ridge: f32,
        color: [f32; 4],
    ) {
        let middle = Vec3::new(x[0] + x[1], y[0] + y[1], z[0] + z[1]) * 0.5;
        let (wide, deep, high) = (x[1] - x[0], z[1] - z[0], y[1] - y[0]);
        let shape = PieceShape::Gable { ridge };
        self.add(if wide >= deep {
            Piece::new(shape, middle, Vec3::new(wide, high, deep), color)
        } else {
            Piece::new(shape, middle, Vec3::new(deep, high, wide), color)
                .turned(Quat::from_rotation_y(FRAC_PI_2))
        });
    }

    /// Pieces put so many times round an upright line through `middle`. What is made looks
    /// out along -Z from it.
    pub(crate) fn around(&mut self, middle: Vec3, times: u16, mut make: impl FnMut(u16, &mut Kit)) {
        for index in 0..times {
            let mut one = Kit::default();
            make(index, &mut one);
            let turned = TAU * f32::from(index) / f32::from(times);
            self.add_all(one.pieces, middle, Quat::from_rotation_y(turned));
        }
    }

    /// A building of some storeys with its windows, a foot and a cornice.
    pub(crate) fn storeys(&mut self, x: [f32; 2], y: [f32; 2], z: [f32; 2], look: &Storeys) {
        self.slab(x, y, z, look.wall);
        let storey = (y[1] - y[0] - look.foot) / f32::from(look.floors.max(1));
        for wall in Wall::of_box(x, z) {
            let long = wall.long;
            let bays = (long / look.bay).round().max(1.0) as u16;
            for floor in 0..look.floors {
                let sill = y[0] + look.foot + (f32::from(floor) + 0.28) * storey;
                wall.openings(self, [0.6, long - 0.6], sill, bays, &look.window);
            }
            let ends = [-0.25, long + 0.25];
            wall.slab(self, ends, [y[1] - 0.5, y[1] + 0.5], [-0.4, 0.3], look.trim);
        }
    }

    /// Fills an outline between two heights, in strips a metre wide along
    /// X. The edges of the strips show, so walls go round it.
    pub(crate) fn fill(&mut self, outline: &[[f32; 2]], y: [f32; 2], color: [f32; 4]) {
        let (low, high) = outline
            .iter()
            .fold((f32::MAX, f32::MIN), |(low, high), at| {
                (low.min(at[0]), high.max(at[0]))
            });
        let strips = (high - low).ceil().max(1.0) as u16;
        let wide = (high - low) / f32::from(strips);
        for strip in 0..strips {
            let x = low + (f32::from(strip) + 0.5) * wide;
            let mut crossings: Vec<f32> = outline
                .iter()
                .zip(outline.iter().cycle().skip(1))
                .filter(|(a, b)| (a[0] > x) != (b[0] > x))
                .map(|(a, b)| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]))
                .collect();
            crossings.sort_by(f32::total_cmp);
            for between in crossings.as_chunks::<2>().0 {
                self.slab([x - wide * 0.5, x + wide * 0.5], y, *between, color);
            }
        }
    }

    /// The pieces gathered.
    pub(crate) fn into_pieces(self) -> Vec<Piece> {
        self.pieces
    }

    /// The model, as one part that does not move and cannot be broken.
    pub(crate) fn finish(self, name: &str) -> LandmarkModel {
        LandmarkModel {
            // One part that stands on the ground cannot be out of order.
            assembly: Assembly::new(vec![Part {
                name: name.to_owned(),
                on: None,
                at: Vec3::ZERO,
                connection: Connection::Fixed,
                pieces: self.pieces,
            }])
            .unwrap_or_default(),
            rides: Vec::new(),
            rooms: Vec::new(),
            flags: Vec::new(),
            made_of: None,
            ..LandmarkModel::default()
        }
    }

    /// The same of a material that can be broken.
    pub(crate) fn finish_of(self, name: &str, material: Material) -> LandmarkModel {
        LandmarkModel {
            made_of: Some(material),
            ..self.finish(name)
        }
    }
}

/// How a building of [`Kit::storeys`] looks.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Storeys {
    pub(crate) wall: [f32; 4],
    pub(crate) trim: [f32; 4],
    pub(crate) window: Opening,
    pub(crate) floors: u8,
    /// How high the wall is under its lowest storey, and how far apart its windows are, in
    /// metres.
    pub(crate) foot: f32,
    pub(crate) bay: f32,
}

/// The space of a room between two values along each axis, in metres.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hollow {
    pub(crate) x: [f32; 2],
    pub(crate) y: [f32; 2],
    pub(crate) z: [f32; 2],
}

impl Hollow {
    /// Its walls from indoors, the front one first. Seen from indoors they
    /// run from right to left too.
    pub(crate) fn walls(&self) -> Vec<Wall> {
        let outside = Wall::of_box(self.x, self.z);
        outside.iter().map(|wall| wall.inside(0.0)).collect()
    }

    /// The room for whoever is in it, with its lights.
    pub(crate) fn room(&self, lights: Vec<RoomLight>) -> Room {
        Room {
            low: Vec3::new(self.x[0], self.y[0], self.z[0]),
            high: Vec3::new(self.x[1], self.y[1], self.z[1]),
            lights,
        }
    }
}

/// How an opening in a wall is finished.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Opening {
    /// How wide it is, and how high to the top or to where its arch
    /// springs.
    pub(crate) wide: f32,
    pub(crate) high: f32,
    /// Whether it has a round arch over it.
    pub(crate) arched: bool,
    /// The colour of its frame.
    pub(crate) frame: [f32; 4],
    /// Whether it is lit from inside after dark.
    pub(crate) lit: bool,
}

/// The line of a wall on the ground, with places on it given as metres
/// along it, up it and out from it. Seen from outside it runs from right to
/// left, as an outline does that goes round with the inside on the right of
/// whoever walks it from the front's left corner.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Wall {
    from: Vec3,
    turned: Quat,
    /// How long it is.
    pub(crate) long: f32,
    /// Whether this is the side seen from indoors.
    indoors: bool,
}

impl Wall {
    /// The wall from one corner to the next, each as X and Z.
    pub(crate) fn new(from: [f32; 2], to: [f32; 2]) -> Self {
        let (x, z) = (to[0] - from[0], to[1] - from[1]);
        Self {
            from: Vec3::new(from[0], 0.0, from[1]),
            turned: Quat::from_rotation_y((-z).atan2(x)),
            long: x.hypot(z),
            indoors: false,
        }
    }

    /// Every wall round an outline.
    pub(crate) fn round(outline: &[[f32; 2]]) -> Vec<Self> {
        outline
            .iter()
            .zip(outline.iter().cycle().skip(1))
            .map(|(from, to)| Self::new(*from, *to))
            .collect()
    }

    /// The four walls of a box, the front one first.
    pub(crate) fn of_box(x: [f32; 2], z: [f32; 2]) -> Vec<Self> {
        Self::round(&[[x[0], z[0]], [x[1], z[0]], [x[1], z[1]], [x[0], z[1]]])
    }

    /// A box on the wall, between two values along, up and out.
    pub(crate) fn slab(
        &self,
        kit: &mut Kit,
        along: [f32; 2],
        up: [f32; 2],
        out: [f32; 2],
        color: [f32; 4],
    ) {
        self.shape(kit, PieceShape::Box, along, up, out, color);
    }

    /// Any shape on the wall, its X along it and its Z out of it.
    pub(crate) fn shape(
        &self,
        kit: &mut Kit,
        shape: PieceShape,
        along: [f32; 2],
        up: [f32; 2],
        out: [f32; 2],
        color: [f32; 4],
    ) {
        let mut one = Kit::default();
        one.shape(shape, along, up, [-out[1], -out[0]], color);
        kit.add_all(one.pieces, self.from, self.turned);
    }

    /// A wall of round arches that stand open, `bays` of them, each `wide` metres wide and `high`
    /// to where its arch springs, between two heights.
    pub(crate) fn arcade(
        &self,
        kit: &mut Kit,
        up: [f32; 2],
        thick: f32,
        (bays, wide, high): (u16, f32, f32),
        color: [f32; 4],
    ) {
        /// How many strips the wall over each arch is made of.
        const STRIPS: u8 = 10;
        let (step, half) = (self.long / f32::from(bays.max(1)), wide * 0.5);
        let out = [-thick, 0.0];
        for bay in 0..=bays {
            let at = f32::from(bay) * step;
            let pier = (step - wide) * 0.5;
            let along = [(at - pier).max(0.0), (at + pier).min(self.long)];
            self.slab(kit, along, up, out, color);
        }
        let strip = wide / f32::from(STRIPS);
        for (bay, index) in (0..bays).flat_map(|bay| (0..STRIPS).map(move |index| (bay, index))) {
            let from = f32::from(index) * strip - half;
            let middle = from + strip * 0.5;
            let arch = up[0] + high + (half * half - middle * middle).max(0.0).sqrt();
            let along = (f32::from(bay) + 0.5) * step + from;
            self.slab(kit, [along, along + strip], [arch, up[1]], out, color);
        }
    }

    /// The wall itself, `thick` metres thick inward from the line, between
    /// two heights, with a doorway through it: `wide` metres wide, `high` to
    /// where its round arch springs, with its middle `along` the wall. It
    /// stands on the lower of the two heights.
    pub(crate) fn with_doorway(
        &self,
        kit: &mut Kit,
        up: [f32; 2],
        thick: f32,
        (along, wide, high): (f32, f32, f32),
        color: [f32; 4],
    ) {
        /// How many strips the wall over the arch is made of.
        const STRIPS: u8 = 24;
        let out = [-thick, 0.0];
        let half = wide * 0.5;
        self.slab(kit, [0.0, along - half], up, out, color);
        self.slab(kit, [along + half, self.long], up, out, color);
        let strip = wide / f32::from(STRIPS);
        for index in 0..STRIPS {
            let from = -half + f32::from(index) * strip;
            let middle = from + strip * 0.5;
            let arch = up[0] + high + (half * half - middle * middle).max(0.0).sqrt();
            self.slab(
                kit,
                [along + from, along + from + strip],
                [arch, up[1]],
                out,
                color,
            );
        }
    }

    /// A frame round a doorway of [`Self::with_doorway`], on this face of
    /// the wall.
    pub(crate) fn door_frame(
        &self,
        kit: &mut Kit,
        foot: f32,
        (along, wide, high): (f32, f32, f32),
        color: [f32; 4],
    ) {
        /// How many straight lengths the arch is made of, and how wide the
        /// frame is, in metres.
        const LENGTHS: u8 = 12;
        const WIDE_M: f32 = 0.2;
        let half = wide * 0.5;
        for side in [-half - WIDE_M, half] {
            let along = [along + side, along + side + WIDE_M];
            self.slab(kit, along, [foot, foot + high], [0.0, 0.08], color);
        }
        let mut one = Kit::default();
        let out = half + WIDE_M * 0.5;
        let at = |step: u8| {
            let turn = std::f32::consts::PI * f32::from(step) / f32::from(LENGTHS);
            Vec3::new(
                along + out * turn.cos(),
                foot + high + out * turn.sin(),
                0.0,
            )
        };
        for step in 0..LENGTHS {
            one.add(Piece::bar(at(step), at(step + 1), WIDE_M, color));
        }
        kit.add_all(one.pieces, self.from, self.turned);
    }

    /// How the wall is turned from one that looks out along -Z.
    pub(crate) fn turned(&self) -> Quat {
        self.turned
    }

    /// The same wall seen from its other side, `thick` metres further in.
    pub(crate) fn inside(&self, thick: f32) -> Self {
        let along = self.turned.rotate(Vec3::X * self.long);
        let inward = self.turned.rotate(Vec3::Z * thick);
        Self {
            from: self.from + along + inward,
            turned: self.turned * Quat::from_rotation_y(std::f32::consts::PI),
            long: self.long,
            indoors: true,
        }
    }

    /// A round plate on the wall with its middle `along` it and `up` it,
    /// `across` metres wide.
    pub(crate) fn disc(
        &self,
        kit: &mut Kit,
        (along, up): (f32, f32),
        across: f32,
        out: f32,
        color: [f32; 4],
    ) {
        let plate = Piece::drum(
            Vec3::new(along, up, -out * 0.5),
            Vec3::new(across, out, across),
            1.0,
            color,
        )
        .turned(Quat::from_rotation_x(FRAC_PI_2));
        kit.add_all([plate], self.from, self.turned);
    }

    /// An opening with its middle `along` the wall and its foot `sill` up.
    pub(crate) fn opening(&self, kit: &mut Kit, along: f32, sill: f32, opening: &Opening) {
        let mut one = Kit::default();
        let mut pane = |grown: f32, out: f32, color: [f32; 4]| {
            let half = opening.wide * 0.5 + grown;
            one.slab(
                [along - half, along + half],
                [
                    sill - grown,
                    sill + opening.high + if opening.arched { 0.0 } else { grown },
                ],
                [-out, 0.1],
                color,
            );
            if opening.arched {
                one.add(
                    Piece::drum(
                        Vec3::new(along, sill + opening.high, (0.1 - out) * 0.5),
                        Vec3::new(half * 2.0, 0.1 + out, half * 2.0),
                        1.0,
                        color,
                    )
                    .turned(Quat::from_rotation_x(FRAC_PI_2)),
                );
            }
        };
        pane(0.14, FRAME_OUT_M, opening.frame);
        // From indoors a window after dark is not a light.
        let (glass, lit) = if self.indoors {
            (GLASS_INDOORS, false)
        } else {
            (GLASS, opening.lit)
        };
        pane(0.0, GLASS_OUT_M, glass);
        let light = lit.then_some(WINDOW_LIGHT);
        kit.add_all(
            one.pieces.into_iter().map(|piece| Piece {
                light: light.filter(|_| piece.color == GLASS),
                ..piece
            }),
            self.from,
            self.turned,
        );
    }

    /// Openings evenly along the wall between two places, `count` of them.
    /// After dark about two in three are lit.
    pub(crate) fn openings(
        &self,
        kit: &mut Kit,
        between: [f32; 2],
        sill: f32,
        count: u16,
        opening: &Opening,
    ) {
        let step = (between[1] - between[0]) / f32::from(count.max(1));
        for index in 0..count {
            let at = between[0] + step * (f32::from(index) + 0.5);
            // Which ones are lit goes by where they are, so that it is the
            // same every night and on every computer.
            let mark = (index as i32 * 7 + (sill * 3.0) as i32 * 5 + (self.long * 2.0) as i32) % 3;
            self.opening(
                kit,
                at,
                sill,
                &Opening {
                    lit: opening.lit && mark != 0,
                    ..*opening
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_stands_out_from_the_outline() {
        // The front, the right side, the back and the left side.
        let outward = [-Vec3::Z, Vec3::X, Vec3::Z, -Vec3::X];
        for (wall, out) in Wall::of_box([-3.0, 3.0], [-2.0, 2.0]).iter().zip(outward) {
            let mut kit = Kit::default();
            wall.slab(&mut kit, [0.0, wall.long], [0.0, 1.0], [1.0, 1.2], [1.0; 4]);
            let at = kit.pieces[0].center - Vec3::Y * 0.5;
            let reach = 1.1 + if out.x == 0.0 { 2.0 } else { 3.0 };
            assert!(at.distance(out * reach) < 1e-4, "{at:?} {out:?}");
        }
    }

    #[test]
    fn an_outline_is_filled_to_its_area() {
        let mut kit = Kit::default();
        kit.fill(&[[0.0, 0.0], [10.0, 0.0], [0.0, 8.0]], [0.0, 1.0], [1.0; 4]);
        let area: f32 = kit.pieces.iter().map(|it| it.size.x * it.size.z).sum();
        assert!((area - 40.0).abs() < 1e-3, "{area}");
    }

    #[test]
    fn white_and_black_are_what_they_were() {
        assert_eq!(paint([255, 0, 255]), [1.0, 0.0, 1.0, 1.0]);
        assert!((paint([128, 0, 0])[0] - 0.216).abs() < 1e-3);
    }
}
