//! The film the picture is developed on, and how colours are given to it that are to be on
//! the screen as they are.
//!
//! The curve is Stephen Hill's fit of the one of the Academy of Motion Picture Arts and
//! Sciences, as Bevy has it.

/// From the film's own colours back to those of the screen, and from the screen's back to
/// what the film's are made of.
const FROM_FILM: [[f32; 3]; 3] = [
    [1.764741, -0.675778, -0.088963],
    [-0.147028, 1.160252, -0.013224],
    [-0.036337, -0.162436, 1.198773],
];
const TO_FILM: [[f32; 3]; 3] = [
    [0.643038, 0.311187, 0.045775],
    [0.059269, 0.931436, 0.009295],
    [0.005962, 0.063929, 0.930118],
];
/// The numbers of the curve: `(v * (v + A) - B) / (v * (C * v + D) + E)`.
const A: f32 = 0.024_578_6;
const B: f32 = 0.000_090_537;
const C: f32 = 0.983_729;
const D: f32 = 0.432_951;
const E: f32 = 0.238_081;
/// The brightest a colour is taken to be, from 0 to 1. Pure white would need more light than
/// the sun gives.
const BRIGHTEST: f32 = 0.94;

fn through(matrix: &[[f32; 3]; 3], [r, g, b]: [f32; 3]) -> [f32; 3] {
    matrix.map(|row| row[0] * r + row[1] * g + row[2] * b)
}

/// The light, as a share of what is drawn white, that comes out of the film as the linear
/// colour `color`. The shader of the sky does the same.
pub(crate) fn undeveloped(color: [f32; 3]) -> [f32; 3] {
    let film = through(&TO_FILM, color.map(|part| part.clamp(0.0, BRIGHTEST)));
    let light = film.map(|part| {
        let part = part.clamp(0.0, BRIGHTEST);
        let (square, once) = (1.0 - C * part, A - D * part);
        ((once * once + 4.0 * square * (B + E * part)).sqrt() - once) / (2.0 * square)
    });
    through(&FROM_FILM, light).map(|part| part.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Bevy's shader makes of light.
    fn developed(light: [f32; 3]) -> [f32; 3] {
        const IN: [[f32; 3]; 3] = [
            [0.59719, 0.35458, 0.04823],
            [0.07600, 0.90834, 0.01566],
            [0.02840, 0.13383, 0.83777],
        ];
        const OUT: [[f32; 3]; 3] = [
            [1.60475, -0.53108, -0.07367],
            [-0.10208, 1.10813, -0.00605],
            [-0.00327, -0.07276, 1.07602],
        ];
        let film = through(&IN, light).map(|v| (v * (v + A) - B) / (v * (C * v + D) + E));
        through(&OUT, film)
    }

    #[test]
    fn colours_come_out_of_the_film_as_they_were_given() {
        for color in [
            [0.30, 0.52, 0.90],
            [0.006, 0.010, 0.024],
            [0.8, 0.45, 0.25],
            [0.5; 3],
            [0.9; 3],
        ] {
            let out = developed(undeveloped(color));
            for (out, given) in out.iter().zip(color) {
                assert!((out - given).abs() < 0.012, "{color:?} came out as {out:?}");
            }
        }
        assert_eq!(undeveloped([7.0; 3]), undeveloped([BRIGHTEST; 3]));
    }
}
