//! How a phone or a tablet is held, from the angles a browser gives.

use ow_port_platform::InputEvent;

/// The least change of a part of the way up that is told, of 1: about a twentieth of a
/// degree, less than a sensor can feel.
const TOLD_FROM: f32 = 0.001;

/// Which way is up in the axes of the screen, to its right, to its top and out of it. `beta_deg`
/// and `gamma_deg` are the angles of that name of the W3C's Device Orientation, which are about
/// the device and not its picture, and `turned_deg` is how far the picture is turned on it: 90
/// with the top of the device to the left.
///
/// The third angle is about the way up itself and changes nothing here, and where two of them
/// jump, as they do with the device upright, what comes out does not.
fn up_on_screen(beta_deg: f64, gamma_deg: f64, turned_deg: f64) -> Option<[f32; 3]> {
    if !(beta_deg.is_finite() && gamma_deg.is_finite() && turned_deg.is_finite()) {
        return None;
    }
    let (beta, gamma) = (beta_deg.to_radians(), gamma_deg.to_radians());
    let (right, top) = (-beta.cos() * gamma.sin(), beta.sin());
    let (sin, cos) = turned_deg.to_radians().sin_cos();
    Some([
        (right * cos - top * sin) as f32,
        (right * sin + top * cos) as f32,
        (beta.cos() * gamma.cos()) as f32,
    ])
}

/// Watches how the device is tilted, while the game wants to know.
#[derive(Debug, Default)]
pub(crate) struct TiltWatch {
    told: Option<[f32; 3]>,
}

impl TiltWatch {
    /// Begins to watch, or stops.
    pub(crate) fn watch(&mut self, watched: bool) {
        self.told = None;
        crate::watch_tilt(watched);
    }

    /// What there is to tell since the last time.
    pub(crate) fn look(&mut self) -> Option<InputEvent> {
        if crate::tilt_refused() {
            self.told = None;
            return Some(InputEvent::TiltRefused);
        }
        let [beta, gamma, turned] = crate::tilt_now()?;
        self.tell(up_on_screen(beta, gamma, turned)?)
    }

    fn tell(&mut self, up: [f32; 3]) -> Option<InputEvent> {
        let is_known = self.told.is_some_and(|told| {
            let mut parts = told.iter().zip(up);
            parts.all(|(told, now)| (told - now).abs() < TOLD_FROM)
        });
        if is_known {
            return None;
        }
        self.told = Some(up);
        Some(InputEvent::Tilted { up })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(up: Option<[f32; 3]>, wants: [f32; 3]) {
        let up = up.unwrap();
        let far = up.iter().zip(wants).map(|(a, b)| (a - b).abs());
        assert!(far.fold(0.0, f32::max) < 1e-4, "{up:?} is not {wants:?}");
    }

    #[test]
    fn up_is_where_the_screen_shows_it() {
        // Flat on a table, whichever way the picture is.
        close(up_on_screen(0.0, 0.0, 0.0), [0.0, 0.0, 1.0]);
        close(up_on_screen(0.0, 0.0, 90.0), [0.0, 0.0, 1.0]);
        // Upright in the hand, and lying back halfway.
        close(up_on_screen(90.0, 0.0, 0.0), [0.0, 1.0, 0.0]);
        let half = 0.5_f32.sqrt();
        close(up_on_screen(45.0, 0.0, 0.0), [0.0, half, half]);
        // On its side with its top to the left, and then to the right.
        close(up_on_screen(0.0, -90.0, 90.0), [0.0, 1.0, 0.0]);
        close(up_on_screen(0.0, 90.0, -90.0), [0.0, 1.0, 0.0]);
        close(up_on_screen(0.0, 90.0, 270.0), [0.0, 1.0, 0.0]);
        assert_eq!(up_on_screen(f64::NAN, 0.0, 0.0), None);
    }

    #[test]
    fn turned_like_a_wheel_to_the_right_its_right_side_goes_down() {
        // Upright, held the long way: the right side of the picture is down.
        assert!(up_on_screen(90.0 - 20.0, 90.0, 0.0).unwrap()[0] < -0.3);
        // On its side and lying back by 45 degrees. With its top at the left that side
        // comes up, and with its top at the right it goes down.
        assert!(up_on_screen(20.0, -45.0, 90.0).unwrap()[0] < -0.3);
        assert!(up_on_screen(-20.0, 45.0, -90.0).unwrap()[0] < -0.3);
    }

    #[test]
    fn what_has_not_changed_is_not_told_again() {
        let mut watch = TiltWatch::default();
        let up = [0.0, 1.0, 0.0];
        assert_eq!(watch.tell(up), Some(InputEvent::Tilted { up }));
        assert_eq!(watch.tell([0.0005, 1.0, 0.0]), None);
        assert!(watch.tell([0.01, 1.0, 0.0]).is_some());
        // Outside a browser nothing is known.
        watch.watch(true);
        assert_eq!(watch.look(), None);
    }
}
