//! Colouring the ground where there is no picture of it.
//!
//! Outside the region's imagery the globe is coloured from its heights
//! alone: sea by depth, land by height and latitude, with shading from the
//! slope. It is a drawn map, not a photograph, and is replaced tile by tile
//! as real imagery is added.

/// Colours are red, green and blue from 0 to 255, in the sRGB curve.
type Color = [f32; 3];

/// Sea colours by depth in metres.
const SEA: [(f32, Color); 4] = [
    (0.0, [52.0, 108.0, 140.0]),
    (200.0, [30.0, 78.0, 124.0]),
    (2000.0, [18.0, 50.0, 96.0]),
    (6000.0, [8.0, 26.0, 62.0]),
];
/// Land colours by height in metres, for temperate latitudes.
const LAND: [(f32, Color); 6] = [
    (0.0, [104.0, 122.0, 82.0]),
    (300.0, [128.0, 132.0, 92.0]),
    (1000.0, [146.0, 134.0, 100.0]),
    (2200.0, [150.0, 136.0, 118.0]),
    (3500.0, [176.0, 170.0, 164.0]),
    (4800.0, [240.0, 242.0, 246.0]),
];
/// The colour of ice and snow.
const ICE: Color = [238.0, 242.0, 248.0];
/// The colour of dry ground, which dominates the desert belts.
const DRY: Color = [176.0, 152.0, 112.0];
/// The latitude in degrees at the middle of the desert belts.
const DESERT_LATITUDE_DEG: f32 = 24.0;
/// How far from that latitude, in degrees, dry ground reaches.
const DESERT_HALF_WIDTH_DEG: f32 = 12.0;
/// The height in metres up to which the desert belts are fully dry-coloured.
const DRY_UP_TO_M: f32 = 2500.0;
/// The height in metres from which the desert belts are coloured by height alone.
const SNOW_FROM_M: f32 = 4200.0;
/// The latitude in degrees beyond which land is mostly under ice.
const ICE_LATITUDE_DEG: f32 = 66.0;
/// The range in degrees over which ice takes over.
const ICE_BLEND_DEG: f32 = 10.0;
/// The darkest and brightest a slope may make the ground, as multipliers.
const SHADE_RANGE: (f32, f32) = (0.55, 1.35);
/// How much less the sea floor's slopes show than the land's.
const SEA_SHADE_STRENGTH: f32 = 0.35;
/// The direction to the light used for shading: from the north-west and
/// above, as map-makers draw it. East, north and up components.
const LIGHT: [f32; 3] = [-0.5, 0.5, 0.707];
/// Slopes are steepened for display by the ground width of a pixel divided
/// by this many metres, raised to `EXAGGERATION_POWER`, so that mountain
/// ranges read at the scale of a continent.
const EXAGGERATION_REFERENCE_M: f32 = 60.0;
/// See `EXAGGERATION_REFERENCE_M`.
const EXAGGERATION_POWER: f32 = 0.75;

fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Reads a colour ramp at a value.
fn ramp(stops: &[(f32, Color)], value: f32) -> Color {
    let mut previous = stops.first().copied().unwrap_or((0.0, [0.0; 3]));
    for stop in stops {
        if value <= stop.0 {
            let span = (stop.0 - previous.0).max(f32::EPSILON);
            return mix(previous.1, stop.1, (value - previous.0) / span);
        }
        previous = *stop;
    }
    previous.1
}

/// The colour of the ground at a height in metres (negative under the sea)
/// and a latitude in degrees, before shading.
pub fn ground_color(height_m: f32, latitude_deg: f32) -> Color {
    if height_m <= 0.0 {
        return ramp(&SEA, -height_m);
    }
    let latitude = latitude_deg.abs();
    // Dry ground gives way to rock and snow with height.
    let below_snow = 1.0 - ((height_m - DRY_UP_TO_M) / (SNOW_FROM_M - DRY_UP_TO_M)).clamp(0.0, 1.0);
    let dryness = (1.0 - (latitude - DESERT_LATITUDE_DEG).abs() / DESERT_HALF_WIDTH_DEG)
        .clamp(0.0, 1.0)
        * below_snow;
    let iciness = ((latitude - ICE_LATITUDE_DEG) / ICE_BLEND_DEG).clamp(0.0, 1.0);
    let land = mix(ramp(&LAND, height_m), DRY, dryness * 0.6);
    mix(land, ICE, iciness)
}

/// How much to brighten or darken the ground for its slope.
///
/// `east_rise` and `north_rise` are the change in height in metres over one
/// pixel towards the east and north, and `pixel_m` is the width of a pixel
/// on the ground.
pub fn shade(height_m: f32, east_rise: f32, north_rise: f32, pixel_m: f32) -> f32 {
    let exaggeration = (pixel_m / EXAGGERATION_REFERENCE_M)
        .max(1.0)
        .powf(EXAGGERATION_POWER);
    let (slope_east, slope_north) = (
        east_rise * exaggeration / pixel_m,
        north_rise * exaggeration / pixel_m,
    );
    // The surface normal of a slope is (-slope east, -slope north, 1).
    let length = (slope_east * slope_east + slope_north * slope_north + 1.0).sqrt();
    let facing = (-slope_east * LIGHT[0] - slope_north * LIGHT[1] + LIGHT[2]) / length;
    let relative = (facing / LIGHT[2]).clamp(SHADE_RANGE.0, SHADE_RANGE.1);
    if height_m <= 0.0 {
        1.0 + (relative - 1.0) * SEA_SHADE_STRENGTH
    } else {
        relative
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sea_is_blue_and_darker_with_depth() {
        let shallow = ground_color(-5.0, 34.0);
        let deep = ground_color(-5000.0, 34.0);
        assert!(shallow[2] > shallow[0] && deep[2] > deep[0]);
        assert!(deep[2] < shallow[2]);
    }

    #[test]
    fn land_changes_with_height_and_latitude() {
        let lowland = ground_color(50.0, 50.0);
        assert!(lowland[1] > lowland[2], "lowland is green-brown");
        let desert = ground_color(50.0, 24.0);
        assert!(desert[0] > lowland[0], "the desert belt is drier");
        let peak = ground_color(5000.0, 28.0);
        assert!(
            peak.iter().all(|channel| *channel > 200.0),
            "high peaks are snow"
        );
        let polar = ground_color(100.0, -80.0);
        assert!(
            polar.iter().all(|channel| *channel > 230.0),
            "polar land is ice"
        );
    }

    #[test]
    fn slopes_facing_the_light_are_brighter() {
        assert_eq!(shade(100.0, 0.0, 0.0, 30.0), 1.0);
        // Ground rising to the east faces west, towards a north-west light.
        assert!(shade(100.0, 20.0, 0.0, 30.0) > 1.0);
        assert!(shade(100.0, -20.0, 0.0, 30.0) < 1.0);
        // Ground rising to the north faces south, away from it.
        assert!(shade(100.0, 0.0, 20.0, 30.0) < shade(100.0, 0.0, -20.0, 30.0));
        let steep = shade(100.0, -1.0e6, 0.0, 30.0);
        assert_eq!(steep, SHADE_RANGE.0);
        assert!(
            (shade(-100.0, 20.0, 0.0, 30.0) - 1.0).abs()
                < (shade(100.0, 20.0, 0.0, 30.0) - 1.0).abs()
        );
    }
}
