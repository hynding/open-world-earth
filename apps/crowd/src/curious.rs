//! A player who tries whatever there is.
//!
//! What people do on a server cannot be foreseen, so this one goes by what the server offers:
//! uses whatever it may, chooses any line of any list, gets into everything that can be got
//! into and out again, and now and then goes somewhere else. It is the same player each time it
//! is made with the same number, as far as the server's answers are the same.

use ow_math::SeededRng;
use ow_runtime::LightPlayer;
use ow_session::{GroupAsk, PlayerActivity, PlayerStatus};

/// How often somebody thinks again about what to press, in seconds.
const THINKS_EVERY_S: f64 = 0.25;
/// How long somebody is about one thing, in seconds, the shortest and the longest.
const ABOUT_S: (f64, f64) = (8.0, 40.0);
/// How many dollars are in the pocket of whoever is given any.
const DOLLARS: u32 = 500;
/// What may be given to somebody who can ask for things, a few at a time.
const THINGS: &[&str] = &[
    "axe",
    "bat",
    "beach-towel",
    "binoculars",
    "broom",
    "car-jack",
    "coffee",
    "crowbar",
    "cutters",
    "first-aid-kit",
    "fishing-rod",
    "folded-net",
    "fuel-can",
    "goods-box",
    "grappling-line",
    "jetpack",
    "line-launcher",
    "lumber",
    "metal-detector",
    "net-launcher",
    "paint-balls",
    "paint-marker",
    "parachute",
    "pet-treats",
    "petrol-can",
    "prize-tickets",
    "repair-kit",
    "roller-skates",
    "rope",
    "rose",
    "rubber-balls",
    "sand-bucket",
    "scuba-set",
    "shelter-cat",
    "shelter-dog",
    "shelter-parrot",
    "skateboard",
    "sledgehammer",
    "slingshot",
    "snorkel-set",
    "spade",
    "spare-wheel",
    "spike-strip",
    "surfboard",
    "tennis-ball",
    "tent",
    "tomato-seedlings",
    "torch",
    "watering-can",
    "wingsuit",
    "wrench",
    "young-fig-tree",
];
/// What people say.
const WORDS: &[&str] = &[
    "Hello.",
    "Where is everybody?",
    "Look at that!",
    "/g Come over here.",
    "/g I need a hand.",
    "Who has a car?",
];

/// What somebody is about for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum About {
    /// Walks about and uses what is there.
    Strolls,
    /// Runs about and uses what is there.
    Runs,
    /// Stays and uses what is there again and again.
    Lingers,
    /// Goes through the phone, the bag or the things to hold.
    Looks,
    /// Strikes, throws, digs: whatever the thing in hand does.
    Strikes,
    /// Flies with what is on the back.
    Flies,
}

const ABOUTS: &[About] = &[
    About::Strolls,
    About::Strolls,
    About::Runs,
    About::Lingers,
    About::Lingers,
    About::Looks,
    About::Strikes,
    About::Flies,
];

/// What somebody knows besides what the server tells them.
pub(crate) struct Knows<'a> {
    /// Places where there is something to do, latitude and longitude in degrees.
    pub(crate) places: &'a [(f64, f64)],
    /// Where some of them meet now, if anywhere.
    pub(crate) meet_at: Option<(f64, f64)>,
    /// The names of everybody else, as far as they are known.
    pub(crate) names: &'a [String],
    /// Whether they may ask the server for things and to be taken elsewhere, as moderators may.
    pub(crate) may_order: bool,
}

/// The mind of somebody who tries everything.
pub(crate) struct Curious {
    dice: SeededRng,
    about: About,
    left_s: f64,
    think_s: f64,
    heading_rad: f64,
    turns_rad_s: f64,
    /// Where they were told to meet last.
    met_at: Option<(f64, f64)>,
    /// How long they have been in, on or under something, in seconds, and how long they will.
    aboard_s: f64,
    stays_s: f64,
}

impl Curious {
    pub(crate) fn new(number: u64) -> Self {
        Self {
            dice: SeededRng::new(number.wrapping_add(1)),
            about: About::Lingers,
            left_s: 3.0,
            think_s: 0.0,
            heading_rad: number as f64 * 2.399,
            turns_rad_s: 0.0,
            met_at: None,
            aboard_s: 0.0,
            stays_s: 30.0,
        }
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        if all.is_empty() {
            return None;
        }
        all.get(self.dice.index(all.len())).copied()
    }

    /// Begins something else, and may ask to be somewhere else for it.
    fn begins(&mut self, player: &mut LightPlayer, knows: &Knows<'_>) {
        self.left_s = self.dice.range(ABOUT_S.0, ABOUT_S.1);
        self.about = self.one_of(ABOUTS).unwrap_or(About::Strolls);
        self.turns_rad_s = self.dice.range(-0.15, 0.15);
        if knows.may_order {
            let meets = knows.meet_at.filter(|at| self.met_at != Some(*at));
            if let Some(at) = meets {
                self.met_at = Some(at);
                player.order(&format!("travel {} {}", at.0, at.1));
            } else if self.dice.chance(0.3)
                && let Some((latitude, longitude)) = self.one_of(knows.places)
            {
                player.order(&format!("travel {latitude} {longitude}"));
            }
            if self.dice.chance(0.5)
                && let Some(thing) = self.one_of(THINGS)
            {
                player.order(&format!("give {thing} {}", 1 + self.dice.index(3)));
            }
            if self.dice.chance(0.1) {
                player.order(&format!("money {DOLLARS}"));
            }
            if self.dice.chance(0.1) {
                player.order("me");
                player.order("heal");
            }
        }
        if self.dice.chance(0.15)
            && let Some(words) = self.one_of(WORDS)
        {
            player.say(words);
        }
        self.groups(player, knows);
    }

    /// Goes with others, or leaves them.
    fn groups(&mut self, player: &mut LightPlayer, knows: &Knows<'_>) {
        if let Some(by) = player.group().asked_by.first().cloned() {
            player.ask_group(&GroupAsk::Join(by));
        } else if player.group().members.is_empty() {
            if self.dice.chance(0.4) && !knows.names.is_empty() {
                let name = knows.names.get(self.dice.index(knows.names.len()));
                if let Some(name) = name {
                    player.ask_group(&GroupAsk::Invite(name.clone()));
                }
            }
        } else if self.dice.chance(0.15) {
            player.ask_group(&GroupAsk::Leave);
        } else if self.dice.chance(0.2)
            && let Some(member) = player.group().members.first().cloned()
        {
            player.ask_group(&GroupAsk::GoTo(member.name));
        }
    }

    /// Chooses a line of the list that is open, or closes it.
    fn chooses(&mut self, player: &mut LightPlayer, lines: usize) {
        let choice = if self.dice.chance(0.15) {
            0
        } else {
            1 + self.dice.index(lines.clamp(1, 9)) as u8
        };
        let input = player.input_mut();
        input.choice = choice;
        input.choice_presses += 1;
    }

    /// Sets the player's controls for the next frame.
    pub(crate) fn act(&mut self, player: &mut LightPlayer, elapsed_s: f64, knows: &Knows<'_>) {
        let Some(status) = player.status() else {
            return;
        };
        if status.activity == PlayerActivity::Waiting {
            return;
        }
        let activity = status.activity;
        let lines = status.panel.len().saturating_sub(1);
        let is_offered = !status.prompt.is_empty();
        self.left_s -= elapsed_s;
        if self.left_s <= 0.0 {
            self.begins(player, knows);
        }
        let on_foot = matches!(
            activity,
            PlayerActivity::OnFoot | PlayerActivity::Falling | PlayerActivity::Swimming
        );
        if on_foot {
            self.aboard_s = 0.0;
        } else {
            self.aboard_s += elapsed_s;
        }
        self.heading_rad += self.turns_rad_s * elapsed_s;
        self.think_s -= elapsed_s;
        let thinks = self.think_s <= 0.0;
        if thinks {
            self.think_s = THINKS_EVERY_S;
        }
        let input = player.input_mut();
        input.heading_rad = ow_math::wrap_angle(self.heading_rad) as f32;
        if !thinks {
            return;
        }
        if on_foot {
            self.moves_on_foot(player, lines, is_offered);
        } else {
            self.moves_aboard(player, lines, is_offered);
        }
    }

    fn moves_on_foot(&mut self, player: &mut LightPlayer, lines: usize, is_offered: bool) {
        let about = self.about;
        let input = player.input_mut();
        input.forward = match about {
            About::Strolls | About::Runs | About::Flies => 1.0,
            About::Lingers | About::Looks => 0.0,
            About::Strikes => 0.3,
        };
        input.right = 0.0;
        input.sprint = about == About::Runs;
        input.jump = self.dice.chance(0.04);
        input.crouch = self.dice.chance(0.04);
        input.guard = about == About::Strikes && self.dice.chance(0.1);
        input.pitch_rad = self.dice.range(-0.4, 0.3) as f32;
        input.seen_tick = 0;
        if self.dice.chance(0.05) {
            self.heading_rad += self.dice.range(-1.5, 1.5);
        }
        if lines > 0 {
            if self.dice.chance(0.3) {
                self.chooses(player, lines);
            }
            return;
        }
        // What is offered is taken soon, and not at once by everybody in the same tick.
        if is_offered && self.dice.chance(0.25) {
            player.input_mut().use_presses += 1;
            self.stays_s = self.dice.range(5.0, 60.0);
        }
        let input = player.input_mut();
        match about {
            About::Looks if self.dice.chance(0.25) => match self.dice.index(3) {
                0 => input.phone_presses += 1,
                1 => input.bag_presses += 1,
                _ => input.wheel_presses += 1,
            },
            About::Strikes if self.dice.chance(0.5) => match self.dice.index(6) {
                0 => input.push_presses += 1,
                1 => input.grapple_presses += 1,
                2 => input.picture_presses += 1,
                _ => input.strike_presses += 1,
            },
            About::Flies => {
                input.jump = self.dice.chance(0.55);
                if self.dice.chance(0.08) {
                    input.gear_presses += 1;
                }
            }
            _ => {}
        }
    }

    fn moves_aboard(&mut self, player: &mut LightPlayer, lines: usize, is_offered: bool) {
        let gets_out = self.aboard_s > self.stays_s;
        if lines > 0 && self.dice.chance(0.3) {
            self.chooses(player, lines);
        }
        let reverses = self.dice.chance(0.03);
        let input = player.input_mut();
        if self.dice.chance(0.2) {
            input.forward = if reverses {
                -1.0
            } else {
                self.dice.range(0.2, 1.0) as f32
            };
            input.right = self.dice.range(-0.5, 0.5) as f32;
            input.jump = self.dice.chance(0.45);
            input.crouch = self.dice.chance(0.1);
            input.sprint = self.dice.chance(0.3);
        }
        for (chance, presses) in [
            (0.02, &mut input.gear_presses),
            (0.03, &mut input.grapple_presses),
            (0.05, &mut input.push_presses),
            (0.06, &mut input.strike_presses),
            (0.01, &mut input.phone_presses),
        ] {
            if self.dice.chance(chance) {
                *presses += 1;
            }
        }
        if gets_out {
            // Slowly, and with the use control again and again until they are out.
            input.forward = 0.0;
            input.jump = false;
            if self.dice.chance(0.3) {
                input.use_presses += 1;
            }
        } else if is_offered && self.dice.chance(0.02) {
            input.use_presses += 1;
        }
    }
}

/// What a player is told of themselves in a few words, for a log.
pub(crate) fn words_of(status: &PlayerStatus) -> String {
    let panel = status.panel.first().map_or("", String::as_str);
    format!(
        "{} {:?} {:?}",
        status.activity.words(),
        status.prompt,
        panel
    )
}
