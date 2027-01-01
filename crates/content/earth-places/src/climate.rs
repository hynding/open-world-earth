//! The coast of southern California and its climate.

use ow_weather::{Climate, Coast, Month};

/// The climate of the Santa Monica Bay coast. The values are rounded
/// from the published monthly normals for Santa Monica Pier and Los
/// Angeles International Airport; the chances of low cloud, of the
/// Santa Ana wind and of heat waves are estimates of how often each is
/// reported in that month.
pub fn climate() -> Climate {
    let month =
        |high_c, low_c, rain_days, rain_mm, marine_layer, offshore, heat_wave, sea_c| Month {
            high_c,
            low_c,
            rain_days,
            rain_mm,
            marine_layer,
            offshore,
            heat_wave,
            sea_c,
        };
    Climate {
        name: "Santa Monica Bay".to_owned(),
        months: [
            month(18.3, 9.8, 6.0, 75.0, 0.15, 0.10, 0.0, 14.5),
            month(18.2, 10.3, 6.2, 85.0, 0.15, 0.08, 0.0, 14.5),
            month(18.3, 11.2, 5.0, 55.0, 0.20, 0.05, 0.0, 15.0),
            month(19.2, 12.4, 2.8, 18.0, 0.35, 0.03, 0.01, 15.5),
            month(19.8, 14.2, 1.2, 6.0, 0.60, 0.01, 0.01, 17.0),
            month(21.2, 16.0, 0.6, 2.0, 0.70, 0.0, 0.02, 18.5),
            month(23.0, 17.6, 0.3, 0.5, 0.55, 0.0, 0.04, 19.5),
            month(23.8, 18.1, 0.3, 1.0, 0.45, 0.0, 0.05, 20.5),
            month(23.9, 17.5, 0.8, 4.0, 0.35, 0.03, 0.07, 20.0),
            month(23.0, 15.4, 1.8, 14.0, 0.25, 0.08, 0.05, 19.0),
            month(21.0, 12.2, 3.0, 25.0, 0.15, 0.10, 0.01, 17.0),
            month(18.6, 9.8, 5.0, 55.0, 0.12, 0.12, 0.0, 15.5),
        ],
        longitude_deg: -118.5,
        breeze_from_rad: 250.0_f64.to_radians(),
        breeze_m_s: 5.5,
        offshore_from_rad: 40.0_f64.to_radians(),
        storm_from_rad: 170.0_f64.to_radians(),
        inland_warming_c_per_km: 0.5,
        coast: coast(),
        fronts_from_rad: 290.0_f64.to_radians(),
        fronts_m_s: 11.0,
    }
}

/// Southern California from Point Conception to Mexico, to within a few hundred metres around
/// Santa Monica Bay and a few kilometres elsewhere. Its weather is told for Santa Monica Pier.
pub fn coast() -> Coast {
    let shore = [
        (34.450, -120.470),
        (34.410, -119.690),
        (34.270, -119.280),
        (34.086, -119.060),
        (34.045, -118.940),
        (34.001, -118.806),
        (34.027, -118.753),
        (34.036, -118.678),
        (34.039, -118.583),
        (34.038, -118.555),
        (34.030, -118.525),
        (34.010, -118.497),
        (33.985, -118.473),
        (33.963, -118.457),
        (33.940, -118.443),
        (33.885, -118.411),
        (33.840, -118.392),
        (33.810, -118.392),
        (33.775, -118.427),
        (33.736, -118.398),
        (33.706, -118.292),
        (33.760, -118.190),
        (33.740, -118.110),
        (33.655, -118.005),
        (33.595, -117.880),
        (33.460, -117.700),
        (33.200, -117.390),
        (32.530, -117.120),
    ];
    let far = [(32.530, -114.0), (37.0, -114.0), (37.0, -120.470)];
    Coast::new(&shore, &far, (34.010, -118.497))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_as_far_from_the_sea_as_they_are() {
        let coast = coast();
        let inland_m =
            |north: f64, east: f64| coast.inland_m(north.to_radians(), east.to_radians());
        // The Palisades village, downtown Los Angeles, the bay and Catalina.
        assert!((900.0..2_500.0).contains(&inland_m(34.0475, -118.5265)));
        assert!((20_000.0..26_000.0).contains(&inland_m(34.0522, -118.2437)));
        assert!((-9_000.0..-5_000.0).contains(&inland_m(33.96, -118.55)));
        assert!(inland_m(33.39, -118.42) < -25_000.0);
        assert!(inland_m(34.20, -118.50) > 15_000.0);
    }

    #[test]
    fn most_rain_falls_in_winter() {
        let climate = climate();
        let rain_mm = |months: [usize; 3]| -> f64 {
            months
                .iter()
                .map(|month| climate.months[*month].rain_mm)
                .sum()
        };
        assert!(rain_mm([11, 0, 1]) > 50.0 * rain_mm([5, 6, 7]));
    }
}
