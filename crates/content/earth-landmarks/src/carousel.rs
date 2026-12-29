//! The carousel in the building at the foot of the pier.
//!
//! The real one is a three-row carousel of 1922 by the Philadelphia
//! Toboggan Company. Its rows are published; the sizes, the colours and
//! the shapes of the horses here are ours.

use crate::kit::{Kit, paint};
use ow_assembly::{Carousel, CarouselError, CarouselShape, Mount, Piece, PieceShape};
use ow_math::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How far the deck reaches from the middle, and where the housing of the
/// works inside it ends, in metres.
pub(crate) const DECK_M: f32 = 7.6;
pub(crate) const HOUSING_M: f32 = 2.9;
/// How high the top of the deck is over the floor, in metres: one step up.
pub(crate) const DECK_TOP_M: f32 = 0.3;
/// How high the canopy's lower edge is over the deck, in metres.
const CANOPY_M: f32 = 3.7;
/// How far the three rows of horses are from the middle, in metres, and how
/// large the horses in each are beside those of the outer row.
const ROWS_M: [(f32, f32); 3] = [(6.7, 1.0), (5.5, 0.9), (4.35, 0.8)];
/// How many places there are round each row.
const PLACES: u8 = 16;
/// The places where a chariot stands in the two inner rows.
const CHARIOTS_AT: [u8; 2] = [3, 11];
/// How far the middle of a chariot is from the middle of the deck, in
/// metres.
const CHARIOT_M: f32 = 4.95;
/// How far the horses rise, in metres, and how often in one turn.
const RISES_M: f32 = 0.4;
const RISES_IN_TURN: u16 = 4;
/// How high a saddle is over the hooves, and how much lower the place of a
/// sitting rider is measured from, in metres.
const SADDLE_M: f32 = 1.02;
const HIPS_M: f32 = 0.5;
/// How far beside a horse one gets on, in metres.
const DOOR_M: f32 = 0.52;
/// How many times it goes round in a ride, how long each takes, how long it
/// takes to gather speed, and how long it stands for people to get on and
/// off, in seconds.
const TURNS: u16 = 6;
const TURN_S: f32 = 10.0;
const GATHERS_S: f32 = 6.0;
const STANDS_S: f32 = 28.0;
/// The light of its bulbs, in candela per square metre.
const BULB_LIGHT: [f32; 3] = [4.6, 3.5, 1.9];
/// How many panels there are round the edge of the canopy.
const PANELS: u8 = 16;

/// The coats of the horses, with their manes.
const COATS: [([u8; 3], [u8; 3]); 5] = [
    ([238, 232, 220], [206, 190, 158]),
    ([126, 72, 40], [48, 30, 22]),
    ([54, 46, 44], [28, 24, 24]),
    ([196, 150, 92], [238, 226, 196]),
    ([150, 146, 144], [90, 86, 86]),
];
/// The colours of their saddles, with the cloth under each.
const SADDLES: [([u8; 3], [u8; 3]); 4] = [
    ([168, 30, 38], [234, 190, 66]),
    ([28, 74, 150], [226, 92, 60]),
    ([34, 118, 78], [236, 214, 170]),
    ([112, 44, 124], [96, 196, 204]),
];

/// The carousel with its deck's middle over the middle of the hall.
pub(crate) fn carousel() -> Result<Carousel, CarouselError> {
    let mut mounts = Vec::new();
    for (row, (out_m, scale)) in ROWS_M.into_iter().enumerate() {
        for place in 0..PLACES {
            if row > 0 && CHARIOTS_AT.contains(&place) {
                continue;
            }
            let index = usize::from(place) + row * 3;
            let rises = f32::from((place * 2 + row as u8) % 4) * FRAC_PI_2;
            mounts.push(Mount {
                pieces: horse(index, scale),
                out_m,
                around_rad: f32::from(place) * TAU / f32::from(PLACES),
                rises_m: RISES_M,
                phase_rad: rises,
                seats: vec![Vec3::new(0.0, HOOVES_M + SADDLE_M * scale - HIPS_M, 0.1)],
                door: Vec3::X * DOOR_M,
            });
        }
    }
    for place in CHARIOTS_AT {
        mounts.push(Mount {
            pieces: chariot(),
            out_m: CHARIOT_M,
            around_rad: f32::from(place) * TAU / f32::from(PLACES),
            seats: [-0.42, 0.42]
                .map(|aside| Vec3::new(aside, 0.16, 0.42))
                .to_vec(),
            // Out past its side, between it and the outer row.
            door: Vec3::X * 1.15,
            ..Mount::default()
        });
    }
    Carousel::new(CarouselShape {
        deck: deck(),
        deck_m: (HOUSING_M, DECK_M),
        middle: Vec3::Y * DECK_TOP_M,
        mounts,
        turns: TURNS,
        turn_s: TURN_S,
        gathers_s: GATHERS_S,
        stands_s: STANDS_S,
        rises_in_turn: RISES_IN_TURN,
        // In by the door at the front.
        way: vec![Vec3::Z * -24.0, Vec3::Z * -(DECK_M + 0.6)],
    })
}

/// The deck, the canopy over it and the bulbs, all of which turn.
fn deck() -> Vec<Piece> {
    let wood = paint([150, 104, 62]);
    let seam = paint([104, 68, 40]);
    let red = paint([158, 34, 40]);
    let gold = paint([222, 176, 70]);
    let cream = paint([242, 228, 196]);
    let blue = paint([36, 92, 142]);
    let bulb = paint([255, 240, 208]);
    let mut kit = Kit::default();
    let ring = |up: f32, wide: f32, high: f32, color: [f32; 4]| {
        let shape = PieceShape::Prism {
            sides: PANELS * 2,
            top: 1.0,
        };
        Piece::new(shape, Vec3::Y * up, Vec3::new(wide, high, wide), color)
    };
    let wide = DECK_M * 2.0;
    kit.add(ring(-0.01, wide, 0.02, wood));
    kit.add(ring(-0.13, wide + 0.04, 0.2, red));
    kit.add(ring(-0.05, wide + 0.08, 0.04, gold));
    // The underside of the canopy, and its roof.
    kit.add(ring(CANOPY_M + 0.85, wide - 0.1, 0.06, cream));
    kit.add(Piece::new(
        PieceShape::Prism {
            sides: PANELS,
            top: 0.2,
        },
        Vec3::Y * (CANOPY_M + 1.5),
        Vec3::new(wide, 1.2, wide),
        red,
    ));
    for index in 0..PANELS * 2 {
        let turned = Quat::from_rotation_y(f32::from(index) * PI / f32::from(PANELS));
        let mut one = Kit::default();
        // A seam between boards, and a sweep of the canopy with its bulbs.
        one.slab(
            [HOUSING_M, DECK_M - 0.03],
            [0.0, 0.006],
            [-0.02, 0.02],
            seam,
        );
        if index % 2 == 0 {
            one.slab(
                [HOUSING_M, DECK_M - 0.2],
                [CANOPY_M + 0.6, CANOPY_M + 0.82],
                [-0.06, 0.06],
                gold,
            );
            for step in 0..6_u8 {
                let out = HOUSING_M + 0.7 + f32::from(step) * 0.72;
                let at = Vec3::new(out, CANOPY_M + 0.55, 0.0);
                one.add(Piece::block(at, Vec3::splat(0.09), bulb).glowing(BULB_LIGHT));
            }
        }
        kit.add_all(one.into_pieces(), Vec3::ZERO, turned);
    }
    // The panels round its edge, with mirrors and bulbs.
    let across = 2.0 * DECK_M * (PI / f32::from(PANELS)).tan();
    for panel in 0..PANELS {
        let turned = Quat::from_rotation_y((f32::from(panel) + 0.5) * TAU / f32::from(PANELS));
        let half = across * 0.5;
        let color = if panel % 2 == 0 { cream } else { blue };
        let mut one = Kit::default();
        let edge = [DECK_M - 0.06, DECK_M];
        one.slab(edge, [CANOPY_M, CANOPY_M + 0.95], [-half, half], color);
        for up in [CANOPY_M - 0.04, CANOPY_M + 0.9] {
            one.slab(
                [DECK_M - 0.09, DECK_M + 0.05],
                [up, up + 0.1],
                [-half, half],
                gold,
            );
        }
        // An oval glass in a gilt frame, on each face of the panel.
        for (size, deep, color) in [(0.62, 0.12, gold), (0.5, 0.15, paint([196, 214, 222]))] {
            one.add(
                Piece::drum(
                    Vec3::new(DECK_M - 0.03, CANOPY_M + 0.48, 0.0),
                    Vec3::new(size, deep, size * 1.7),
                    1.0,
                    color,
                )
                .turned(Quat::from_rotation_z(FRAC_PI_2)),
            );
        }
        for step in 0..6_u8 {
            let aside = -half + (f32::from(step) + 0.5) * across / 6.0;
            let at = Vec3::new(DECK_M + 0.07, CANOPY_M + 0.95, aside);
            one.add(Piece::block(at, Vec3::splat(0.08), bulb).glowing(BULB_LIGHT));
        }
        kit.add_all(one.into_pieces(), Vec3::ZERO, turned);
    }
    kit.into_pieces()
}

/// How high the hooves are over the deck at the lowest, in metres.
const HOOVES_M: f32 = 0.22;

/// The turn that lays something that stands upright along `way`.
fn upright_to(way: Vec3) -> Quat {
    let way = way.normalize_or(Vec3::Y);
    let axis = Vec3::Y.cross(way).normalize_or(Vec3::X);
    Quat::from_axis_angle(axis, way.y.clamp(-1.0, 1.0).acos())
}

/// A horse at a gallop on its pole. Which one says its colours; `scale` is
/// how large it is.
fn horse(which: usize, scale: f32) -> Vec<Piece> {
    let (coat, mane) = COATS[which % COATS.len()];
    let (saddle, cloth) = SADDLES[which % SADDLES.len()];
    let [coat, mane, saddle, cloth] = [coat, mane, saddle, cloth].map(paint);
    let gold = paint([226, 182, 74]);
    let dark = paint([40, 32, 28]);
    let mut kit = Kit::default();
    let along = Quat::from_rotation_x(FRAC_PI_2);
    // A barrel lying along the way it goes, chest and quarters.
    kit.add(
        Piece::drum(
            Vec3::new(0.0, 0.8, 0.02),
            Vec3::new(0.38, 0.86, 0.42),
            0.94,
            coat,
        )
        .turned(along),
    );
    for (z, wide, high) in [(-0.4, 0.4, 0.46), (0.42, 0.44, 0.48)] {
        for over in [0.0, PI] {
            kit.add(
                Piece::new(
                    PieceShape::Dome,
                    Vec3::new(0.0, 0.81 + if over == 0.0 { 0.115 } else { -0.115 }, z),
                    Vec3::new(wide, high * 0.5, 0.46),
                    coat,
                )
                .turned(Quat::from_rotation_x(over)),
            );
        }
    }
    // The neck, the head and the mane.
    let neck = (Vec3::new(0.0, 0.88, -0.46), Vec3::new(0.0, 1.32, -0.74));
    let limb = |from: Vec3, to: Vec3, wide: f32, top: f32, color: [f32; 4]| {
        let way = to - from;
        let turned = upright_to(way);
        let size = Vec3::new(wide, way.length(), wide);
        Piece::drum((from + to) * 0.5, size, top, color).turned(turned)
    };
    kit.add(limb(neck.0, neck.1, 0.32, 0.6, coat));
    kit.add(limb(
        Vec3::new(0.0, 1.36, -0.68),
        Vec3::new(0.0, 1.16, -1.06),
        0.22,
        0.58,
        coat,
    ));
    kit.add(Piece::bar(
        neck.0 + Vec3::new(0.0, 0.12, 0.16),
        neck.1 + Vec3::new(0.0, 0.1, 0.12),
        0.09,
        mane,
    ));
    for side in [-1.0, 1.0] {
        let x = side * 0.06;
        kit.add(limb(
            Vec3::new(x, 1.4, -0.68),
            Vec3::new(x * 1.3, 1.52, -0.68),
            0.06,
            0.1,
            coat,
        ));
        kit.add(Piece::block(
            Vec3::new(side * 0.095, 1.33, -0.8),
            Vec3::new(0.02, 0.035, 0.035),
            dark,
        ));
        // The bridle.
        kit.add(Piece::bar(
            Vec3::new(side * 0.1, 1.18, -0.98),
            Vec3::new(side * 0.2, 1.06, -0.22),
            0.022,
            gold,
        ));
        // A fore leg and a hind leg: one pair gathered, the other out.
        let fore = if side > 0.0 { -0.3 } else { -0.12 };
        let (hip, knee) = (
            Vec3::new(side * 0.12, 0.7, -0.42),
            Vec3::new(side * 0.13, 0.42, -0.5 + fore * 0.6),
        );
        let hoof = Vec3::new(side * 0.13, 0.12, -0.34 + fore * 0.5);
        kit.add(limb(hip, knee, 0.17, 0.6, coat));
        kit.add(limb(knee, hoof, 0.1, 0.8, coat));
        kit.add(Piece::block(hoof, Vec3::new(0.1, 0.09, 0.12), dark));
        let hock = Vec3::new(side * 0.13, 0.44, 0.62 - fore * 0.2);
        let back = Vec3::new(side * 0.13, 0.1, 0.56 - fore * 0.9);
        kit.add(limb(
            Vec3::new(side * 0.13, 0.74, 0.44),
            hock,
            0.21,
            0.5,
            coat,
        ));
        kit.add(limb(hock, back, 0.1, 0.8, coat));
        kit.add(Piece::block(back, Vec3::new(0.1, 0.09, 0.12), dark));
        // The stirrup.
        kit.add(Piece::bar(
            Vec3::new(side * 0.21, 0.96, 0.06),
            Vec3::new(side * 0.25, 0.5, 0.0),
            0.03,
            saddle,
        ));
    }
    kit.add(limb(
        Vec3::new(0.0, 0.94, 0.62),
        Vec3::new(0.0, 0.42, 0.92),
        0.14,
        0.5,
        mane,
    ));
    // The cloth, the saddle with its back, and the breast strap.
    kit.slab([-0.215, 0.215], [0.72, 1.02], [-0.24, 0.32], cloth);
    kit.slab([-0.225, 0.225], [0.72, 0.76], [-0.25, 0.33], gold);
    kit.slab([-0.17, 0.17], [1.0, 1.07], [-0.18, 0.28], saddle);
    kit.slab([-0.16, 0.16], [1.04, 1.18], [0.24, 0.3], saddle);
    kit.slab([-0.235, 0.235], [0.86, 0.92], [-0.62, -0.3], gold);
    let mut mount = Kit::default();
    mount.add_all(
        kit.into_pieces().into_iter().map(|piece| Piece {
            center: piece.center * scale,
            size: piece.size * scale,
            ..piece
        }),
        Vec3::Y * HOOVES_M,
        Quat::IDENTITY,
    );
    // The pole goes through the deck and up into the canopy.
    mount.post(Vec3::new(0.0, -0.45, -0.2 * scale), 4.6, 0.055, gold);
    mount.into_pieces()
}

/// A chariot for two, which does not rise.
fn chariot() -> Vec<Piece> {
    let red = paint([166, 32, 40]);
    let gold = paint([226, 182, 74]);
    let green = paint([30, 96, 74]);
    let mut kit = Kit::default();
    kit.slab([-0.95, 0.95], [0.05, 0.16], [-0.8, 0.75], green);
    kit.slab([-0.85, 0.85], [0.16, 0.55], [0.3, 0.7], green);
    kit.slab([-0.85, 0.85], [0.55, 1.2], [0.62, 0.72], red);
    kit.slab([-0.95, 0.95], [0.16, 0.7], [-0.86, -0.78], red);
    for side in [-0.95, 0.95] {
        kit.slab([side - 0.04, side + 0.04], [0.1, 0.72], [-0.82, 0.72], red);
        kit.slab(
            [side - 0.06, side + 0.06],
            [0.72, 0.78],
            [-0.86, 0.76],
            gold,
        );
        // A scroll at the front, and a wheel painted on the side.
        for (at, wide) in [
            (Vec3::new(side, 0.95, -0.72), 0.5),
            (Vec3::new(side, 0.42, 0.1), 0.6),
        ] {
            kit.add(
                Piece::drum(at, Vec3::new(wide, 0.12, wide), 1.0, gold)
                    .turned(Quat::from_rotation_z(FRAC_PI_2)),
            );
            kit.add(
                Piece::drum(at, Vec3::new(wide * 0.6, 0.15, wide * 0.6), 1.0, green)
                    .turned(Quat::from_rotation_z(FRAC_PI_2)),
            );
        }
    }
    kit.into_pieces()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_forty_four_horses_and_two_chariots() {
        let carousel = carousel().unwrap();
        let mounts = &carousel.shape().mounts;
        let horses = mounts.iter().filter(|it| it.rises_m > 0.0).count();
        assert_eq!((horses, mounts.len()), (44, 46));
        assert!((80.0..110.0).contains(&carousel.lap_s()));
    }

    #[test]
    fn every_mount_is_got_on_from_the_deck_and_clear_of_the_others() {
        let carousel = carousel().unwrap();
        let mounts = &carousel.shape().mounts;
        for mount in mounts {
            assert!(carousel.carries(carousel.door_at(mount, 0.0)));
        }
        for (index, a) in mounts.iter().enumerate() {
            for b in &mounts[index + 1..] {
                let apart = carousel
                    .mount_at(a, 0.0)
                    .at
                    .distance(carousel.mount_at(b, 0.0).at);
                assert!(apart > 1.1, "{apart} m apart");
            }
        }
    }
}
