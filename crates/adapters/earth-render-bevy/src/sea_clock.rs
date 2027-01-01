//! What waves and leaves go by between the times they are told how the sea and the wind are.
//!
//! A material that is changed is made anew for the graphics card, with all its pictures and
//! numbers, which takes a page some tenths of a millisecond each. So the shaders carry the
//! waves on by the clock that every shader sees, and the materials are only set again when
//! that clock no longer agrees with the sea, or the sea and the wind have changed.

use ow_port_render::SeaDesc;

/// How far the clock may be from the time of the sea before it is set again, in seconds: less
/// than a frame takes.
const OFF_S: f64 = 0.012;
/// How much the rest may change before it is set again: the height of the swell and the tide in
/// metres, how steep ripples are and how much of the sea is white as shares, and the wind in
/// metres per second.
const SWELL_M: f32 = 0.01;
const TIDE_M: f32 = 0.005;
const STEEPER: f32 = 0.01;
const WHITER: f32 = 0.001;
const WIND_M_S: f32 = 0.1;
/// How much stronger or weaker rip currents may have become, as a share.
const RIPS: f32 = 0.02;

/// How the sea was when the clock was last set by it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SeaClock {
    sea: SeaDesc,
    /// The time since the program began, in seconds, and the same as shaders see it, which
    /// begins again every hour.
    began_s: f64,
    showed_s: f32,
}

impl SeaClock {
    /// The clock set by the sea as it is, `began_s` after the program began, when shaders see
    /// the time `showed_s`, both in seconds.
    pub(crate) fn set(sea: SeaDesc, began_s: f64, showed_s: f32) -> Self {
        Self {
            sea,
            began_s,
            showed_s,
        }
    }

    /// The sea as it was then.
    pub(crate) fn sea(&self) -> &SeaDesc {
        &self.sea
    }

    /// What shaders saw as the time then, in seconds.
    pub(crate) fn showed_s(&self) -> f32 {
        self.showed_s
    }

    /// Whether what shaders make of it is still right for the sea as it is at another time.
    pub(crate) fn holds(&self, sea: &SeaDesc, now_s: f64, shows_s: f32) -> bool {
        let off_s = (sea.seconds - self.sea.seconds) - (now_s - self.began_s);
        let near = |a: f32, b: f32, by: f32| (a - b).abs() <= by;
        off_s.abs() <= OFF_S
            && shows_s >= self.showed_s
            && near(sea.swell_m, self.sea.swell_m, SWELL_M)
            && near(sea.tide_m, self.sea.tide_m, TIDE_M)
            && near(sea.ripple_scale, self.sea.ripple_scale, STEEPER)
            && near(sea.rips, self.sea.rips, RIPS)
            && near(sea.white, self.sea.white, WHITER)
            && (sea.wind - self.sea.wind).length() <= WIND_M_S
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_holds_while_the_sea_goes_on_as_the_clock_does() {
        let sea = SeaDesc {
            seconds: 1.0e9,
            swell_m: 1.0,
            ..SeaDesc::default()
        };
        let clock = SeaClock::set(sea, 3_590.0, 3_590.0);
        let later = |seconds: f64| SeaDesc {
            seconds: sea.seconds + seconds,
            ..sea
        };
        assert!(clock.holds(&later(5.0), 3_595.0, 3_595.0));
        // The sea stood still, or ran ahead.
        assert!(!clock.holds(&later(0.0), 3_595.0, 3_595.0));
        assert!(!clock.holds(&later(5.1), 3_595.0, 3_595.0));
        // Shaders began to count anew.
        assert!(!clock.holds(&later(15.0), 3_605.0, 5.0));
        // The swell has risen.
        let higher = SeaDesc {
            swell_m: 1.2,
            ..later(5.0)
        };
        assert!(!clock.holds(&higher, 3_595.0, 3_595.0));
    }
}
