//! What the landmarks are built with: colours, walls, windows and arches.
//!
//! A [`Kit`] gathers pieces. Sizes are in metres. A model has Y up from the
//! ground and its front looks along -Z, with +X on the right of someone
//! looking out from the front.

use ow_assembly::{Assembly, Connection, Part, Piece, PieceShape};
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;
use std::f32::consts::FRAC_PI_2;

/// The light of a lit window, in candela per square metre: a warm room
/// behind glass.
const WINDOW_LIGHT: [f32; 3] = [3.2, 2.4, 1.15];
/// Window glass by day.
const GLASS: [f32; 4] = [0.035, 0.05, 0.065, 1.0];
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

    /// The model, as one part that does not move.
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
            trains: Vec::new(),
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
}

impl Wall {
    /// The wall from one corner to the next, each as X and Z.
    pub(crate) fn new(from: [f32; 2], to: [f32; 2]) -> Self {
        let (x, z) = (to[0] - from[0], to[1] - from[1]);
        Self {
            from: Vec3::new(from[0], 0.0, from[1]),
            turned: Quat::from_rotation_y((-z).atan2(x)),
            long: x.hypot(z),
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
        pane(0.0, GLASS_OUT_M, GLASS);
        let light = opening.lit.then_some(WINDOW_LIGHT);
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
