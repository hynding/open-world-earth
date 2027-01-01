//! What players without screens do with themselves.

use ow_runtime::LightPlayer;
use ow_session::PlayerActivity;

/// What one of them is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Doing {
    /// Walks, and turns now and then.
    Walk,
    /// Runs, and turns more often.
    Run,
    /// Gets into a car that is at hand and drives.
    Drive,
    /// Flies about with the jetpack every player starts with.
    Fly,
    /// Stands still.
    Stand,
}

impl Doing {
    const ALL: [(&'static str, Self); 5] = [
        ("walk", Self::Walk),
        ("run", Self::Run),
        ("drive", Self::Drive),
        ("fly", Self::Fly),
        ("stand", Self::Stand),
    ];

    /// The one of this name.
    pub(crate) fn named(name: &str) -> Option<Self> {
        let mut all = Self::ALL.iter();
        all.find(|(known, _)| *known == name.trim())
            .map(|(_, doing)| *doing)
    }

    /// What it is called.
    pub(crate) fn name(self) -> &'static str {
        let mut all = Self::ALL.iter();
        all.find(|(_, doing)| *doing == self)
            .map_or("", |(name, _)| name)
    }
}

/// How often somebody looks whether there is something to get into, in seconds.
const TRIES_EVERY_S: f64 = 1.0;
/// How long the jetpack is on and off in turn, in seconds: about even it holds a height.
const THRUST_S: (f64, f64) = (1.0, 0.8);

/// One player's mind: what they are about and where they are in it.
pub(crate) struct Mind {
    pub(crate) doing: Doing,
    /// Tells players apart, so that they do not all turn together.
    number: usize,
    now_s: f64,
    tried_s: f64,
}

impl Mind {
    pub(crate) fn new(doing: Doing, number: usize) -> Self {
        Self {
            doing,
            number,
            now_s: 0.0,
            tried_s: 0.0,
        }
    }

    /// Sets the player's controls for the next frame.
    pub(crate) fn act(&mut self, player: &mut LightPlayer, elapsed_s: f64) {
        let Some((activity, prompt)) = player
            .status()
            .filter(|status| status.activity != PlayerActivity::Waiting)
            .map(|status| (status.activity, status.prompt.to_lowercase()))
        else {
            return;
        };
        self.now_s += elapsed_s;
        // A way of their own that bends slowly, and back again.
        let bends = (self.now_s * 0.12 + self.number as f64).sin() * 1.2;
        let heading_rad = self.number as f64 * 2.399 + bends;
        let may_try = self.now_s - self.tried_s >= TRIES_EVERY_S;
        let input = player.input_mut();
        input.heading_rad = ow_math::wrap_angle(heading_rad) as f32;
        input.forward = 1.0;
        input.right = 0.0;
        input.sprint = false;
        input.jump = false;
        match self.doing {
            Doing::Stand => input.forward = 0.0,
            Doing::Walk => {}
            Doing::Run => input.sprint = true,
            Doing::Drive if activity == PlayerActivity::Driving => {
                input.forward = 0.5;
                input.right = bends as f32 * 0.15;
            }
            Doing::Drive => {
                // The car stands right ahead of them in a world that was spread.
                input.heading_rad = 0.0;
                if may_try && prompt.contains("drive") {
                    self.tried_s = self.now_s;
                    input.use_presses += 1;
                }
            }
            Doing::Fly if activity == PlayerActivity::Jetpack => {
                input.jump = self.now_s % (THRUST_S.0 + THRUST_S.1) < THRUST_S.0;
            }
            Doing::Fly => {
                input.jump = true;
                if may_try {
                    self.tried_s = self.now_s;
                    input.gear_presses += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_doing_goes_by_its_name() {
        for (name, doing) in Doing::ALL {
            assert_eq!(Doing::named(name), Some(doing));
            assert_eq!(doing.name(), name);
        }
        assert_eq!(Doing::named("sing"), None);
    }
}
