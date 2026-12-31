//! The signs over the Santa Monica Freeway, Interstate 10, that say which way
//! out comes next.
//!
//! The streets they name are where the map has them, and the distances are
//! measured from it. Where along the road each stands is ours, and so is how
//! it looks: the numbers of the exits are left out.

use crate::kit::{Kit, paint};
use ow_assembly::{Piece, lettering};
use ow_destruction::Material;
use ow_math::{Quat, Vec3};
use ow_runtime::LandmarkModel;

/// How far the legs stand from the middle of the roadway, in metres: beside a
/// roadway 14 m wide, and clear of the one next to it.
const LEG_OUT_M: f32 = 8.0;
/// How wide a leg is, and how far it goes into the ground, in metres.
const LEG_WIDE_M: f32 = 0.4;
const LEG_SUNK_M: f32 = 0.6;
/// The underside of the signs and their height, in metres: a truck 4.3 m high
/// goes under.
const UNDER_M: f32 = 5.4;
const SIGN_HIGH_M: f32 = 2.3;
/// The width of a sign, and how far its middle is from that of the road, in
/// metres.
const SIGN_WIDE_M: f32 = 7.2;
const SIGN_OUT_M: f32 = 3.8;
/// How far before the frame the signs hang, in metres.
const SIGN_BEFORE_M: f32 = 0.5;
/// The heights of the two rails of the frame, in metres.
const RAILS_UP_M: [f32; 2] = [5.9, 7.2];
/// How many slanting bars the frame has.
const BARS: u8 = 12;
/// The most of a line's width its sign leaves, in metres, and the height of
/// its capitals.
const LETTER_M: f32 = 0.42;
/// The light the lamps throw back from the letters after dark, in candela per
/// square metre.
const LETTER_LIGHT: [f32; 3] = [1.1, 1.1, 1.0];

/// A frame over a roadway with a sign over its left half and one over its
/// right half, of two lines each. Its front is what drivers see.
fn over_the_road(left: [&str; 2], right: [&str; 2]) -> LandmarkModel {
    let steel = paint([146, 150, 152]);
    let green = paint([0, 92, 62]);
    let white = paint([244, 246, 244]);
    let mut kit = Kit::default();
    let half = LEG_WIDE_M * 0.5;
    let top_m = RAILS_UP_M[1] + 0.2;
    for x in [-LEG_OUT_M, LEG_OUT_M] {
        kit.slab(
            [x - 0.45, x + 0.45],
            [-LEG_SUNK_M, 0.35],
            [-0.45, 0.45],
            paint([170, 168, 160]),
        );
        kit.slab([x - half, x + half], [0.35, top_m], [-half, half], steel);
    }
    for up in RAILS_UP_M {
        kit.slab(
            [-LEG_OUT_M, LEG_OUT_M],
            [up - 0.1, up + 0.1],
            [-0.1, 0.1],
            steel,
        );
    }
    let [low, high] = RAILS_UP_M;
    let bay = LEG_OUT_M * 2.0 / f32::from(BARS);
    for index in 0..BARS {
        let x = (f32::from(index) + 0.5) * bay - LEG_OUT_M;
        let slant = (high - low).atan2(bay);
        let slant = if index % 2 == 0 { slant } else { -slant };
        let size = Vec3::new(bay.hypot(high - low), 0.08, 0.08);
        let bar = Piece::block(Vec3::new(x, (low + high) * 0.5, 0.0), size, steel);
        kit.add(bar.turned(Quat::from_rotation_z(slant)));
    }
    // Whoever faces the front has -X on their right.
    for (x, lines) in [(SIGN_OUT_M, left), (-SIGN_OUT_M, right)] {
        let wide = SIGN_WIDE_M * 0.5;
        let front = -SIGN_BEFORE_M;
        for hanger in [x - wide * 0.6, x + wide * 0.6] {
            for up in RAILS_UP_M {
                kit.slab(
                    [hanger - 0.05, hanger + 0.05],
                    [up - 0.05, up + 0.05],
                    [front, 0.0],
                    steel,
                );
            }
        }
        let over_m = UNDER_M + SIGN_HIGH_M;
        kit.slab(
            [x - wide, x + wide],
            [UNDER_M, over_m],
            [front - 0.06, front],
            white,
        );
        kit.slab(
            [x - wide + 0.08, x + wide - 0.08],
            [UNDER_M + 0.08, over_m - 0.08],
            [front - 0.08, front - 0.05],
            green,
        );
        for (words, share) in lines.into_iter().zip([0.7, 0.28]) {
            let at = Vec3::new(x, UNDER_M + SIGN_HIGH_M * share, front - 0.09);
            for stroke in lettering(words, LETTER_M, 0.03, white) {
                kit.add(stroke.carried(at, Quat::IDENTITY).glowing(LETTER_LIGHT));
            }
        }
    }
    kit.finish_of("freeway sign", Material::Steel)
}

/// Towards the sea, before Cloverfield Boulevard.
pub(crate) fn cloverfield() -> LandmarkModel {
    over_the_road(
        ["10 WEST", "SANTA MONICA"],
        ["CLOVERFIELD BLVD", "1/4 MILE"],
    )
}

/// Towards the sea, before Lincoln Boulevard.
pub(crate) fn lincoln() -> LandmarkModel {
    over_the_road(
        ["10 WEST", "PACIFIC COAST HWY"],
        ["LINCOLN BLVD", "1/2 MILE"],
    )
}

/// Away from the sea, before 20th Street.
pub(crate) fn twentieth() -> LandmarkModel {
    over_the_road(["10 EAST", "LOS ANGELES"], ["20TH ST", "1/4 MILE"])
}

/// Away from the sea, before Centinela Avenue.
pub(crate) fn centinela() -> LandmarkModel {
    over_the_road(["BUNDY DR", "1 MILE"], ["CENTINELA AVE", "3/4 MILE"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_assembly::lettering_width_m;

    #[test]
    fn a_line_fits_its_sign_and_a_truck_goes_under() {
        for words in ["CLOVERFIELD BLVD", "PACIFIC COAST HWY"] {
            assert!(lettering_width_m(words, LETTER_M) < SIGN_WIDE_M - 0.4);
        }
        for model in [cloverfield(), lincoln(), twentieth(), centinela()] {
            for piece in model.pieces() {
                let inside = piece.center.x.abs() < LEG_OUT_M - 0.5;
                let under_m = piece.center.y - piece.extent_m() * 0.5;
                assert!(!inside || piece.size.x > 1.0 || under_m > 5.0, "{piece:?}");
                assert!(!inside || piece.center.y > UNDER_M, "{piece:?}");
            }
        }
    }
}
