//! The choices a person can make when starting a client, shared by the
//! command line and the page address.

use crate::mods::{SHIPPED as SHIPPED_MODS, mod_named, needed_by};
use crate::places::{DEFAULT_PLACE, PLACES, STARTS, place, start};
use crate::scenarios::{SHIPPED, shipped_scenario};
use ow_geo::Geodetic;
use ow_mods::{MOST_MODS, Mod};
use ow_port_audio::Outlet;
use ow_port_physics::{PhysicsError, PhysicsPort};
use ow_port_storage::StoragePort;
use ow_rules::RuleSet;
use ow_runtime::earth::{CameraPose, EarthViewerConfig, Newcomers, Tour};
use ow_runtime::play::{Hearing, VoiceMode};
use ow_runtime::play::{Lasting, PlayConfig};
use ow_runtime::{Entry, PlacedLandmark, PlacedWheel};
use ow_scenario::{Scenario, built_in};
use ow_session::{Neighbour, SaveGame, ServerArea};
use ow_sky::WorldTime;
use ow_sound::EarRules;
use ow_viewer::MapStyle;
use ow_weather::WeatherKind;
use ow_world::QualityTier;
use std::path::Path;

/// How a client starts: where it looks from, when, and how finely.
#[derive(Debug, Clone, PartialEq)]
pub struct EarthOptions {
    /// How many times a second a dedicated server advances the world.
    pub tick_rate_hz: f64,
    /// Where the camera starts.
    pub view: CameraPose,
    /// The moment the sun and sky start at.
    pub time: WorldTime,
    /// World seconds that pass per real second.
    pub time_rate: f64,
    /// The quality tier, or `None` to choose from the device.
    pub tier: Option<QualityTier>,
    /// Let detail drop when frames run slow.
    pub adaptive_detail: bool,
    /// Follow the tour from the start.
    pub tour: bool,
    /// A way the camera goes from the start in place of that tour.
    pub flight: Option<Tour>,
    /// The named version of the world to show. `base` is the world as
    /// surveyed; any other state uses its own layers where the tileset has
    /// them and the base ones elsewhere.
    pub state: String,
    /// Draw buildings, roads and trees.
    pub city: bool,
    /// Show place names.
    pub names: bool,
    /// Start in the map view.
    pub map: bool,
    /// The kind of map the ground is drawn as while nobody plays.
    pub map_style: MapStyle,
    /// Play, starting on the ground here, instead of flying the camera.
    pub play: Option<PlayStart>,
    /// The scenario to play.
    pub scenario: Scenario,
    /// Play with the arcade rules: quicker, more forgiving.
    pub arcade: bool,
    /// Start the player this far above the ground, in metres, already
    /// falling.
    pub aloft_m: Option<f64>,
    /// The weather to hold for the whole session, or `None` to let it
    /// follow the climate, the date and the seed.
    pub weather: Option<WeatherKind>,
    /// What the player starts with besides the usual: items, by what the
    /// catalogue calls them, and how many of each.
    pub carries: Vec<(String, u32)>,
    /// The seed of the weather. Equal seeds give equal weather.
    pub weather_seed: u64,
    /// Rules laid over the presets, under the scenario's own.
    pub rules: RuleSet,
    /// The mods laid over the world, in the order they were given.
    pub mods: Vec<Mod>,
    /// Which of those nobody named: another needs them. By their names.
    pub mods_brought: Vec<String>,
    /// Which engine simulates bodies where this app simulates any.
    pub physics: PhysicsChoice,
    /// When the player is heard by those nearby, in a session with others.
    pub voice: VoiceMode,
    /// How the player hears the world.
    pub hearing: Hearing,
    /// The part of the map a dedicated server looks after, when several
    /// share it.
    pub area: Option<ServerArea>,
    /// The other servers of the map, to hand players to.
    pub neighbours: Vec<Neighbour>,
    /// The key the servers of one map share; 0 for none, and then no
    /// player is handed over or taken.
    pub server_key: u64,
    /// Keep a recording of the play session, for playing back on a
    /// headless server. An app that can save one sets this; it has no
    /// name in [`EarthOptions::set`].
    pub record: bool,
    /// A saved game to carry on from. Set with
    /// [`EarthOptions::set_save_bytes`], which also moves the start and
    /// the clock to the save's.
    pub load: Option<SaveGame>,
    /// Whether the player comes into that save from outside, at another place than where it
    /// left them.
    pub(crate) arrives: bool,
    /// Whether the game opens with the ways to begin, for somebody who has just come, if
    /// that was said. [`EarthOptions::receive_newcomers`] settles it where it was not.
    pub welcome: Option<bool>,
    /// Whether somebody asked for something in particular: a place, a scenario, a saved
    /// game, a map or detail that stays as it is.
    is_particular: bool,
    /// What the player is to be told as the game opens, if there is anything.
    opening_words: Option<String>,
}

/// The options whose use says that somebody knows what they came for.
const PARTICULAR: [&str; 9] = [
    "view",
    "map",
    "tour",
    "state",
    "play",
    "scenario",
    "aloft",
    "carry",
    "fixed-detail",
];

/// Where a player starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayStart {
    /// Latitude in degrees north.
    pub latitude_deg: f64,
    /// Longitude in degrees east.
    pub longitude_deg: f64,
    /// The compass direction faced, in degrees clockwise from north.
    pub heading_deg: f64,
    /// About how high the deck stood on is, in metres above the
    /// ellipsoid, where the start is not on the ground.
    pub deck_m: Option<f64>,
}

/// How far above the ellipsoid the camera waits, in metres, until the
/// player has been put on the ground.
const WAITING_HEIGHT_M: f64 = 60.0;
/// The greatest height a player may start at, in metres: about where a
/// jump aeroplane flies.
const MAX_ALOFT_M: f64 = 6_000.0;
/// The scenario played unless one is named.
const DEFAULT_SCENARIO: &str = "free-play";
/// The names the `weather` option takes, with the kind each holds.
const WEATHER_NAMES: [(&str, WeatherKind); 10] = [
    ("clear", WeatherKind::Clear),
    ("partly-cloudy", WeatherKind::PartlyCloudy),
    ("overcast", WeatherKind::Overcast),
    ("marine-layer", WeatherKind::MarineLayer),
    ("fog", WeatherKind::Fog),
    ("drizzle", WeatherKind::Drizzle),
    ("rain", WeatherKind::Rain),
    ("storm", WeatherKind::Storm),
    ("heat-wave", WeatherKind::HeatWave),
    ("santa-ana", WeatherKind::SantaAna),
];

/// Which physics engine simulates bodies. Both are behind the same port,
/// so nothing else in the application knows which was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhysicsChoice {
    /// Rapier, the first adapter and the default.
    #[default]
    Rapier,
    /// Avian, the second adapter. Not in the browser build, where the
    /// threads it starts are not to be had.
    #[cfg(not(target_arch = "wasm32"))]
    Avian,
    /// Jolt, the third adapter. Not in the browser build, which would need
    /// a C++ compiler for it.
    #[cfg(not(target_arch = "wasm32"))]
    Jolt,
}

impl PhysicsChoice {
    /// Every engine of this build, the default first.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) const ALL: [Self; 3] = [Self::Rapier, Self::Avian, Self::Jolt];

    /// The names the `physics` option takes.
    #[cfg(not(target_arch = "wasm32"))]
    pub const NAMES: &'static str = "rapier, avian, jolt";
    /// The names the `physics` option takes.
    #[cfg(target_arch = "wasm32")]
    pub const NAMES: &'static str = "rapier";

    /// The engine with this name, if there is one in this build.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "rapier" => Some(Self::Rapier),
            #[cfg(not(target_arch = "wasm32"))]
            "avian" => Some(Self::Avian),
            #[cfg(not(target_arch = "wasm32"))]
            "jolt" => Some(Self::Jolt),
            _ => None,
        }
    }

    /// The name the `physics` option knows this engine by.
    pub fn name(self) -> &'static str {
        match self {
            Self::Rapier => "rapier",
            #[cfg(not(target_arch = "wasm32"))]
            Self::Avian => "avian",
            #[cfg(not(target_arch = "wasm32"))]
            Self::Jolt => "jolt",
        }
    }

    /// A new, empty world on this engine.
    ///
    /// # Errors
    /// When the engine cannot be started.
    pub(crate) fn world(self) -> Result<Box<dyn PhysicsPort>, PhysicsError> {
        Ok(match self {
            Self::Rapier => Box::new(earth_physics_rapier::RapierPhysics::new()),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Avian => Box::new(earth_physics_avian::AvianPhysics::new()),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Jolt => Box::new(earth_physics_jolt::JoltPhysics::new()?),
        })
    }
}

impl Default for EarthOptions {
    /// The default view in the early afternoon of 4 September 2024, the day
    /// the region's imagery was taken, with time passing at its real rate.
    fn default() -> Self {
        Self {
            tick_rate_hz: crate::TICK_RATE_HZ,
            view: place(DEFAULT_PLACE).or(PLACES.first()).map_or(
                CameraPose::from_degrees(34.0, -118.5, 5_000.0, 0.0, -30.0),
                |p| p.pose(),
            ),
            time: WorldTime::from_utc(2024, 9, 4, 20, 30, 0.0),
            time_rate: 1.0,
            tier: None,
            adaptive_detail: true,
            tour: false,
            flight: None,
            state: "base".to_owned(),
            city: true,
            names: true,
            map: false,
            map_style: MapStyle::default(),
            play: None,
            scenario: built_in(DEFAULT_SCENARIO).unwrap_or_else(|| Scenario {
                id: DEFAULT_SCENARIO.to_owned(),
                title: "Free play".to_owned(),
                ..Scenario::default()
            }),
            arcade: false,
            aloft_m: None,
            weather: None,
            weather_seed: 0,
            carries: Vec::new(),
            rules: RuleSet::new(),
            mods: Vec::new(),
            mods_brought: Vec::new(),
            physics: PhysicsChoice::default(),
            voice: VoiceMode::default(),
            hearing: Hearing::default(),
            area: None,
            neighbours: Vec::new(),
            server_key: 0,
            record: false,
            load: None,
            arrives: false,
            welcome: None,
            is_particular: false,
            opening_words: None,
        }
    }
}

impl EarthOptions {
    /// The names [`EarthOptions::set`] accepts, with what each takes.
    pub const HELP: &'static str = "\
  physics rapier|avian|jolt                  which engine simulates bodies
                                             (rapier unless said)
  area SOUTH,WEST,NORTH,EAST                 the part of the map a server looks
                                             after, in degrees
  neighbour NAME=ADDRESS=SOUTH,WEST,NORTH,EAST
                                             another server of the map and its
                                             part; may be given more than once
  server-key N                               a whole number above 0 that the
                                             servers of one map share
  view NAME|LAT,LON,HEIGHT[,HEADING,PITCH]   where to look from: a place name
                                             (globe, california, bay, street,
                                             village, pier, palisades, ridge)
                                             or degrees and metres
  time YYYY-MM-DDTHH:MMZ                     the moment, in UTC
  time-rate N                                world seconds per real second;
                                             when playing, the day, the
                                             weather and the streets keep
                                             this pace too
  quality low|medium|high|ultra              the quality tier
  fixed-detail                               never lower detail to save frames
  tour                                       fly the tour from space to the
                                             Palisades
  state NAME                                 the version of the world to show
                                             (default: base)
  map                                        start in the map view
  map-style satellite|street|terrain         what the ground is drawn as while
                                             nobody plays
  no-city                                    leave out buildings, roads and
                                             trees
  no-names                                   leave out place names
  play NAME|LAT,LON[,HEADING]                play on the ground instead of
                                             flying: a start (street, beach,
                                             village, bluff, stables, trail, golf,
                                             airport, jets, shop) or degrees
  scenario NAME                              what to play: free-play,
                                             tutorial-on-foot,
                                             tutorial-swimming,
                                             tutorial-driving, or one of
                                             those in scenarios/ by its name,
                                             such as pier-triathlon, or in
                                             missions/, such as
                                             ring-in-the-sand; one that has a
                                             start of its own needs no play
                                             option
  arcade                                     quicker, more forgiving rules
  aloft METRES                               start the player this high over
                                             the ground, already falling
  voice hold|open|off                        when the players nearby hear this
                                             one: while B is held (unless
                                             said), whenever they speak, or
                                             never, and then nobody is heard
  sound full|night                           how far apart loud and quiet sounds
                                             are: as wide as speakers allow
                                             (unless said), or closer together
                                             for playing late
  captions                                   show in words what is heard, such
                                             as [car horn, to the left]
  mono                                       play everything in the middle, for
                                             one ear or one speaker
  headphones                                 the sounds of the world come from
                                             all round the head, above and below
                                             too; for headphones only
  no-score                                   without the music that follows what
                                             happens
  volume NAME=SHARE                          how loud effects, ambience, music,
                                             voice or interface is, from 0 to 2
                                             (1 unless said); may be given for
                                             each
  weather NAME                               hold one kind of weather: clear,
                                             partly-cloudy, overcast,
                                             marine-layer, fog, drizzle, rain,
                                             storm, heat-wave or santa-ana
  carry ITEM[:COUNT][,ITEM[:COUNT]...]       what the player starts with
                                             besides the usual, by what the
                                             catalogue calls it; what can be
                                             held or worn is
  welcome on|off                             open with the ways to begin, for
                                             somebody new, or not. Unless said,
                                             the game does so when it is played
                                             and none of view, map, tour, state,
                                             play, scenario, aloft, carry and
                                             fixed-detail is given
  weather-seed N                             which run of weather the days
                                             follow (default: 0)
  rule NAME=VALUE                            set one rule of the simulation,
                                             such as traffic.density=2; may
                                             be given many times
  mod NAME[,NAME...]                         lay a mod that ships over the
                                             world, such as skate-plaza; those
                                             it needs come with it. The later
                                             has its way where two set the same
                                             thing. On the server and the
                                             desktop also a file, a folder or a
                                             bundle, and given many times";

    /// Sets one option by name. A value that cannot be understood is
    /// reported and changes nothing.
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
        let value = value.trim();
        match name {
            "welcome" => {
                self.welcome = Some(match value {
                    "on" | "" => true,
                    "off" => false,
                    _ => return Err(format!("welcome is on or off, not {value:?}")),
                });
            }
            "view" => self.view = parse_view(value)?,
            "time" => self.time = parse_time(value)?,
            "time-rate" => {
                self.time_rate = value
                    .parse::<f64>()
                    .ok()
                    .filter(|rate| rate.is_finite())
                    .ok_or_else(|| format!("time-rate needs a number, not {value:?}"))?;
            }
            "quality" => {
                self.tier = Some(QualityTier::from_name(value).ok_or_else(|| {
                    format!("quality is low, medium, high or ultra, not {value:?}")
                })?);
            }
            "physics" => {
                self.physics = PhysicsChoice::named(value).ok_or_else(|| {
                    format!("physics is one of {}, not {value:?}", PhysicsChoice::NAMES)
                })?;
            }
            "voice" => {
                self.voice = VoiceMode::named(value)
                    .ok_or_else(|| format!("voice is hold, open or off, not {value:?}"))?;
            }
            "sound" => {
                self.hearing.ear = match value {
                    "full" => EarRules::default(),
                    "night" => EarRules::night(),
                    _ => return Err(format!("sound is full or night, not {value:?}")),
                };
            }
            "captions" => self.hearing.captions = true,
            "mono" => self.hearing.mono = true,
            "headphones" => self.hearing.outlet = Outlet::Headphones,
            "no-score" => self.hearing.score = false,
            "volume" => {
                let problem = || {
                    format!(
                        "volume is NAME=SHARE, a name of effects, ambience, music, voice or \
                         interface and a share from 0 to 2, not {value:?}"
                    )
                };
                let (name, share) = value.split_once('=').ok_or_else(problem)?;
                let share = share
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|share| (0.0..=2.0).contains(share))
                    .ok_or_else(problem)?;
                let volumes = &mut self.hearing.volumes;
                *match name.trim() {
                    "effects" => &mut volumes.effects,
                    "ambience" => &mut volumes.ambience,
                    "music" => &mut volumes.music,
                    "voice" => &mut volumes.voice,
                    "interface" => &mut volumes.interface,
                    _ => return Err(problem()),
                } = share;
            }
            "area" => self.area = Some(parse_area(value)?),
            "neighbour" => {
                let problem =
                    || format!("neighbour is NAME=ADDRESS=SOUTH,WEST,NORTH,EAST, not {value:?}");
                let (name, rest) = value.split_once('=').ok_or_else(problem)?;
                let (address, area) = rest.rsplit_once('=').ok_or_else(problem)?;
                if name.trim().is_empty() || address.trim().is_empty() {
                    return Err(problem());
                }
                self.neighbours.push(Neighbour {
                    name: name.trim().to_owned(),
                    address: address.trim().to_owned(),
                    area: parse_area(area)?,
                });
            }
            "server-key" => {
                self.server_key = value
                    .parse::<u64>()
                    .ok()
                    .filter(|key| *key != 0)
                    .ok_or_else(|| {
                        format!("server-key is a whole number above 0, not {value:?}")
                    })?;
            }
            "fixed-detail" => self.adaptive_detail = false,
            "tour" => self.tour = true,
            "state" => {
                if value.is_empty()
                    || !value
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                {
                    return Err(format!(
                        "state is a name of lower-case letters, digits and hyphens, not {value:?}"
                    ));
                }
                self.state = value.to_owned();
            }
            "map" => self.map = true,
            "map-style" => {
                self.map_style = MapStyle::named(value).ok_or_else(|| {
                    let names = MapStyle::ALL.map(MapStyle::name).join(", ");
                    format!("map-style is one of {names}, not {value:?}")
                })?;
            }
            "no-city" => self.city = false,
            "no-names" => self.names = false,
            "play" => self.play = Some(parse_start(value)?),
            "scenario" => {
                self.scenario = built_in(value)
                    .or_else(|| shipped_scenario(value))
                    .ok_or_else(|| {
                        let shipped = SHIPPED.iter().chain(&crate::missions::MISSIONS);
                        let shipped: Vec<&str> = shipped.map(|(name, _)| *name).collect();
                        format!(
                            "scenario is free-play, tutorial-on-foot, tutorial-swimming, \
                             tutorial-driving, {}, not {value:?}",
                            shipped.join(", ")
                        )
                    })?;
            }
            "arcade" => self.arcade = true,
            "carry" => {
                self.carries = value
                    .split(',')
                    .map(|part| {
                        let (item, count) = part.split_once(':').unwrap_or((part, "1"));
                        let count = count.trim().parse::<u32>().ok().filter(|count| *count > 0);
                        match (item.trim(), count) {
                            ("", _) | (_, None) => Err(format!(
                                "carry looks like bat,rubber-balls:20, not {value:?}"
                            )),
                            (item, Some(count)) => Ok((item.to_owned(), count)),
                        }
                    })
                    .collect::<Result<_, _>>()?;
            }
            "aloft" => {
                self.aloft_m = Some(
                    value
                        .parse::<f64>()
                        .ok()
                        .filter(|height_m| (1.0..=MAX_ALOFT_M).contains(height_m))
                        .ok_or_else(|| {
                            format!(
                                "aloft is a height in metres from 1 to {MAX_ALOFT_M}, \
                                 not {value:?}"
                            )
                        })?,
                );
            }
            "weather" => {
                self.weather = Some(
                    WEATHER_NAMES
                        .iter()
                        .find(|(name, _)| *name == value)
                        .map(|(_, kind)| *kind)
                        .ok_or_else(|| {
                            let names: Vec<&str> =
                                WEATHER_NAMES.iter().map(|(name, _)| *name).collect();
                            format!("weather is one of {}, not {value:?}", names.join(", "))
                        })?,
                );
            }
            "weather-seed" => {
                self.weather_seed = value
                    .parse::<u64>()
                    .map_err(|_| format!("weather-seed needs a whole number, not {value:?}"))?;
            }
            "rule" => {
                // Several apart by commas, since a page's address names an option once.
                for rule in value.split(',') {
                    self.set_rule(rule)?;
                }
            }
            "mod" => {
                for name in value.split(',') {
                    let name = name.trim();
                    if !SHIPPED_MODS.iter().any(|(shipped, _)| *shipped == name) {
                        let shipped: Vec<&str> =
                            SHIPPED_MODS.iter().map(|(name, _)| *name).collect();
                        return Err(format!("mod is {}, not {name:?}", shipped.join(", ")));
                    }
                    let no_files = |_: &Path| Err(std::io::ErrorKind::NotFound.into());
                    self.add_mod_named(name, no_files)?;
                }
            }
            other => return Err(format!("unknown option {other:?}")),
        }
        self.is_particular |= PARTICULAR.contains(&name);
        Ok(())
    }

    /// Has the game open with the ways to begin if somebody plays who asked for nothing in
    /// particular, unless the `welcome` option says how it is to be. An app calls this when
    /// it has read all it was asked for.
    pub fn receive_newcomers(&mut self) {
        let is_plain = !self.is_particular && self.load.is_none();
        self.welcome = Some(self.welcome.unwrap_or(is_plain));
    }

    /// Sets one number of a rule set, written `traffic.density=2`.
    fn set_rule(&mut self, rule: &str) -> Result<(), String> {
        let problem = || format!("rule looks like traffic.density=2, not {rule:?}");
        let (name, number) = rule.split_once('=').ok_or_else(problem)?;
        let name = name.trim();
        let is_a_name =
            |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_';
        if name.is_empty() || !name.chars().all(is_a_name) {
            return Err(problem());
        }
        let number = number
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .ok_or_else(problem)?;
        self.rules
            .set(name, number)
            .map_err(|error| format!("rule {rule:?}: {error}"))
    }

    /// True for options that are switches and take no value.
    pub fn is_switch(name: &str) -> bool {
        matches!(
            name,
            "tour"
                | "fixed-detail"
                | "map"
                | "no-city"
                | "no-names"
                | "arcade"
                | "captions"
                | "mono"
                | "headphones"
                | "no-score"
        )
    }

    /// Lays a mod over those there are already, in place of one with its name
    /// that came only because another needs it.
    pub fn add_mod(&mut self, it: Mod) -> Result<(), String> {
        if let Some(index) = self.mods_brought.iter().position(|id| *id == it.id) {
            self.mods_brought.remove(index);
            self.mods.retain(|other| other.id != it.id);
        }
        if self.mods.len() >= MOST_MODS {
            return Err(format!("a world has at most {MOST_MODS} mods"));
        }
        if self.mods.iter().any(|other| other.id == it.id) {
            return Err(format!("the mod {} is given twice", it.id));
        }
        self.mods.push(it);
        Ok(())
    }

    /// Lays the mod that ships under a name, or the one in the file, bundle or
    /// folder that `read` reads with what lies beside it, over those there are
    /// already, and with it the mods it needs, where they are found.
    pub fn add_mod_named(
        &mut self,
        named: &str,
        mut read: impl FnMut(&Path) -> std::io::Result<Vec<u8>>,
    ) -> Result<(), String> {
        let it = mod_named(named, &mut read)?;
        let needed = needed_by(&it, named, &self.mods, read);
        self.add_mod(it)?;
        for other in needed {
            let id = other.id.clone();
            self.add_mod(other)?;
            self.mods_brought.push(id);
        }
        Ok(())
    }

    /// Plays the scenario written in `text`, in the scenario file format;
    /// its script, if it has one, is in the language of the app's script
    /// adapter.
    pub fn set_scenario_text(&mut self, text: &str) -> Result<(), String> {
        self.scenario = Scenario::parse(text)
            .map_err(|error| format!("the scenario does not read: {error}"))?;
        self.is_particular = true;
        Ok(())
    }

    /// What the player is to be told as the game opens, such as that their saved
    /// games do not read.
    pub fn opening_words(&self) -> Option<&str> {
        self.opening_words.as_deref()
    }

    /// Carries on from the newest game in `store`, as [`Self::set_save_bytes`]
    /// does, and says in words which it was. With nothing there to carry on
    /// from, play starts where the options already say, or on the street.
    pub fn set_newest_save(&mut self, store: &mut dyn StoragePort) -> Result<String, String> {
        let games = ow_runtime::saved_games(store);
        self.opening_words = games.words();
        let passed_over = match games.unreadable.len() {
            0 => String::new(),
            1 => "; one other save does not read and was passed over".to_owned(),
            many => format!("; {many} other saves do not read and were passed over"),
        };
        let Some(found) = games.newest else {
            if self.starts_at().is_none() {
                self.set("play", "street")?;
            }
            return Ok(match &self.opening_words {
                Some(words) => words.clone(),
                None => "there is no saved game yet, so this is a new one".to_owned(),
            });
        };
        self.set_save_bytes(&found.save.encode())?;
        Ok(format!("carrying on from {}{passed_over}", found.name))
    }

    /// Carries on from the saved game in `bytes`: play starts where and
    /// when the game was saved, on the world state it was saved on, with
    /// what the player had and the world as it had been left.
    pub fn set_save_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        let save =
            SaveGame::decode(bytes).map_err(|error| format!("the save does not read: {error}"))?;
        self.set_save(save);
        Ok(())
    }

    fn set_save(&mut self, save: SaveGame) {
        self.play = Some(PlayStart {
            latitude_deg: save.latitude_rad.to_degrees(),
            longitude_deg: save.longitude_rad.to_degrees(),
            heading_deg: save.facing_rad.to_degrees(),
            deck_m: save.height_m,
        });
        self.time = WorldTime::from_unix_seconds(save.world_seconds);
        self.weather_seed = save.weather_seed;
        self.state = save.state.clone();
        self.aloft_m = None;
        self.load = Some(save);
        self.arrives = false;
    }

    /// Goes on with the world a server keeps in `store`, if there is one, as
    /// [`Self::set_world_bytes`] does, and gives the words for it. One that is there and does
    /// not read is an error, so that no world is lost by beginning another over it.
    pub fn set_kept_world(&mut self, store: &mut dyn StoragePort) -> Result<String, String> {
        let worlds = ow_runtime::saved_games(store);
        let Some(found) = worlds.newest else {
            let Some((name, why)) = worlds.unreadable.first() else {
                return Ok("a new world begins, and is kept".to_owned());
            };
            let why = match why {
                ow_runtime::Unreadable::Newer => "is of a newer version of the game",
                ow_runtime::Unreadable::Damaged => "is damaged",
            };
            return Err(format!(
                "{name} {why}: move it out of the folder to begin a new world"
            ));
        };
        let before = if worlds.lost_the_last {
            ". The newest cannot be read, so this is the one before it"
        } else {
            ""
        };
        let words = format!(
            "the world goes on from {}, with {} players who were in it and {} broken things{before}",
            found.name,
            found.save.players.len(),
            found.save.damage.len(),
        );
        self.set_world_bytes(&found.save.encode())?;
        Ok(words)
    }

    /// Goes on with the world that a server kept, in the bytes of its save: players start
    /// where these options say, and those who were in it before where they were.
    pub fn set_world_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        let save =
            SaveGame::decode(bytes).map_err(|error| format!("the world does not read: {error}"))?;
        if !save.is_a_servers {
            return Err("that is a game of somebody's own, not the world of a server".to_owned());
        }
        self.state = save.state.clone();
        self.load = Some(save);
        Ok(())
    }

    /// Lays the rules written in `text`, one `name value` pair to a line,
    /// over the rules set so far.
    pub fn add_rules_text(&mut self, text: &str) -> Result<(), String> {
        let rules =
            RuleSet::parse(text).map_err(|error| format!("the rules do not read: {error}"))?;
        self.rules.overlay(&rules);
        Ok(())
    }

    /// These options for somebody who steps into the world from the viewer: where and when
    /// they do, with the game as they `left` it if they were in it before.
    pub(crate) fn entered(&self, entry: &Entry, left: Option<SaveGame>) -> Self {
        let mut options = self.clone();
        if let (true, Some(game)) = (entry.as_left, &left) {
            options.set_save(game.clone());
            return options;
        }
        options.arrives = true;
        options.play = Some(PlayStart {
            latitude_deg: entry.latitude_rad.to_degrees(),
            longitude_deg: entry.longitude_rad.to_degrees(),
            heading_deg: entry.heading_rad.to_degrees(),
            deck_m: None,
        });
        options.time = WorldTime::from_unix_seconds(entry.world_seconds);
        options.weather = entry.weather.or(self.weather);
        options.aloft_m = None;
        options.load = left.or_else(|| self.load.clone()).map(|mut game| {
            game.latitude_rad = entry.latitude_rad;
            game.longitude_rad = entry.longitude_rad;
            game.facing_rad = entry.heading_rad;
            game.height_m = None;
            game.world_seconds = entry.world_seconds;
            game
        });
        options
    }

    /// The big wheels of the world. With the buildings left out, so are
    /// they.
    fn wheels(&self) -> Vec<PlacedWheel> {
        if self.city {
            crate::places::big_wheels()
        } else {
            Vec::new()
        }
    }

    /// The landmarks of the world, left out with the buildings.
    fn landmarks(&self) -> Vec<PlacedLandmark> {
        if self.city {
            earth_landmarks::landmarks()
        } else {
            Vec::new()
        }
    }

    /// Where a player starts, when these options are for playing: where
    /// the `play` option says, or else where the scenario begins.
    pub fn starts_at(&self) -> Option<PlayStart> {
        self.play.or_else(|| {
            self.scenario.start.map(|start| PlayStart {
                latitude_deg: start.latitude_deg,
                longitude_deg: start.longitude_deg,
                heading_deg: start.heading_deg,
                deck_m: None,
            })
        })
    }

    /// How high over the ground a player starts, in metres, or `None` on
    /// it. A scenario that begins in the sky does so only at its own start.
    fn starts_aloft_m(&self) -> Option<f64> {
        self.aloft_m.or_else(|| {
            let start = self.scenario.start?;
            start.aloft_m.filter(|_| self.play.is_none())
        })
    }

    /// The viewer configuration these options describe.
    pub fn viewer_config(&self) -> EarthViewerConfig {
        // When playing, the camera waits over the start until the player
        // is on the ground, then follows them.
        let start = self.starts_at();
        let view = start.map_or(self.view, |start| {
            CameraPose::from_degrees(
                start.latitude_deg,
                start.longitude_deg,
                WAITING_HEIGHT_M + self.starts_aloft_m().unwrap_or(0.0),
                start.heading_deg,
                -15.0,
            )
        });
        EarthViewerConfig {
            play: start.is_some(),
            voice: self.voice,
            hearing: self.hearing,
            fixed_sounds: if self.city {
                crate::places::fixed_sounds()
            } else {
                Vec::new()
            },
            time_rate: self.time_rate,
            tier: self.tier,
            adaptive_detail: self.adaptive_detail,
            tour: self
                .flight
                .clone()
                .or_else(|| self.tour.then(crate::places::tour)),
            state: self.state.clone(),
            built: self.city,
            labels: self.names,
            map: self.map,
            style: self.map_style,
            wheels: self.wheels(),
            landmarks: self.landmarks(),
            beach_kept_clear: if self.city {
                crate::places::beach_kept_clear()
            } else {
                Vec::new()
            },
            newcomers: Newcomers {
                welcome: self.welcome == Some(true),
                ..if self.city {
                    crate::places::newcomers()
                } else {
                    Newcomers::default()
                }
            },
            fireworks_from: self.city.then(crate::places::fireworks_from),
            air_show_at: self.city.then(crate::places::air_show_at),
            air_routes: if self.city {
                crate::places::air_routes()
            } else {
                Vec::new()
            },
            sea_routes: if self.city {
                crate::places::sea_routes()
            } else {
                Vec::new()
            },
            climate: earth_places::climate::climate(),
            eelgrass: crate::places::eelgrass(),
            ..EarthViewerConfig::new(view, self.time)
        }
    }

    /// The play session these options describe, when they ask for one.
    pub fn play_config(&self) -> Option<PlayConfig> {
        let start = self.starts_at()?;
        let mut config = PlayConfig::free_play(
            Geodetic::from_degrees(start.latitude_deg, start.longitude_deg, 0.0),
            start.heading_deg.to_radians(),
        );
        config.state = self.state.clone();
        config.scenario = self.scenario.clone();
        config.arcade = self.arcade;
        config.aloft_m = self.starts_aloft_m();
        config.build = crate::BUILD.to_owned();
        config.deck_m = start.deck_m;
        // The sun, the shops' hours, the streets and the weather all keep
        // the session's clock, which starts at the moment asked for.
        config.start_time = self.time;
        config.weather_seed = self.weather_seed;
        config.carries = self.carries.clone();
        config.record = self.record;
        config.load = self.load.clone();
        config.arrives = self.arrives;
        // A recording is played back by itself, and knows nothing of who comes back later.
        config.lasting = if self.record {
            Lasting::Briefly
        } else {
            Lasting::WithFriends
        };
        config.rules = self.rules.clone();
        config.mods = self.mods.clone();
        config.area = self.area;
        config.neighbours = self.neighbours.clone();
        place_world(&mut config, self.city);
        // Options given by name win over the same rule given in a file.
        let mut named = Vec::new();
        if (self.time_rate - 1.0).abs() > f64::EPSILON {
            named.push(("time.speed", self.time_rate));
        }
        if let Some(kind) = self.weather {
            named.push(("weather.fixed", f64::from(kind.number())));
        }
        for (name, value) in named {
            // Both names are well formed, so neither is refused.
            let _ = config.rules.set(name, value);
        }
        Some(config)
    }
}

/// What the place to practise in is known by.
const PRACTICE_ID: &str = "try-it-out";

/// Puts what is known of the Earth into the settings of a session: its
/// climate and lore, its bus lines, hospitals, stables and the like, and with `city` also what is left
/// out with the buildings. Sessions and replays of them both get their places
/// here, because a replay with other places drifts from what was recorded.
pub(crate) fn place_world(config: &mut PlayConfig, city: bool) {
    use crate::{missions, places, scenarios, transit};
    config.climate = earth_places::climate::climate();
    config.lore = earth_places::lore::lore();
    if city {
        config.wheels = places::big_wheels();
        config.landmarks = earth_landmarks::landmarks();
        config.lifeguard_posts = places::lifeguard_posts();
        config.missions = missions::shipped_missions();
        config.practice = scenarios::shipped_scenario(PRACTICE_ID);
    }
    config.courts = places::volleyball_courts();
    config.cab_stops = places::cab_stops();
    config.hospitals = places::hospitals();
    config.police_stations = places::police_stations();
    config.halls = places::halls();
    config.stations = places::rescue_stations();
    config.bus_lines = transit::bus_lines();
    config.tram_stations = transit::tram_stations();
    config.train_stations = transit::train_stations();
    config.stables = places::stables();
    config.yards = places::yards();
    config.sea_routes = places::sea_routes();
    config.telescopes = places::telescopes();
    config.chess_tables = places::chess_tables();
    config.rings = places::rings();
}

/// Reads where a camera is and looks: the name of a place, or
/// `LAT,LON,HEIGHT[,HEADING,PITCH]` in degrees and metres.
pub fn parse_view(text: &str) -> Result<CameraPose, String> {
    if let Some(named) = place(text) {
        return Ok(named.pose());
    }
    let problem = || {
        format!(
            "view is a place name or LAT,LON,HEIGHT[,HEADING,PITCH] in degrees and metres, not {text:?}"
        )
    };
    let numbers: Vec<f64> = text
        .split(',')
        .map(|part| part.trim().parse::<f64>().ok().filter(|n| n.is_finite()))
        .collect::<Option<_>>()
        .ok_or_else(problem)?;
    let (latitude, longitude, height, heading, pitch) = match numbers.as_slice() {
        [latitude, longitude, height] => (*latitude, *longitude, *height, 0.0, -30.0),
        [latitude, longitude, height, heading, pitch] => {
            (*latitude, *longitude, *height, *heading, *pitch)
        }
        _ => return Err(problem()),
    };
    if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err(problem());
    }
    Ok(CameraPose::from_degrees(
        latitude, longitude, height, heading, pitch,
    ))
}

fn parse_area(text: &str) -> Result<ServerArea, String> {
    let problem = || {
        format!(
            "an area is SOUTH,WEST,NORTH,EAST in degrees, south of north and west of east, \
             not {text:?}"
        )
    };
    let numbers: Vec<f64> = text
        .split(',')
        .map(|part| part.trim().parse::<f64>().ok().filter(|n| n.is_finite()))
        .collect::<Option<_>>()
        .ok_or_else(problem)?;
    let [south, west, north, east] = numbers[..] else {
        return Err(problem());
    };
    if !(-90.0 <= south && south < north && north <= 90.0)
        || !(-180.0 <= west && west < east && east <= 180.0)
    {
        return Err(problem());
    }
    Ok(ServerArea {
        south_rad: south.to_radians(),
        west_rad: west.to_radians(),
        north_rad: north.to_radians(),
        east_rad: east.to_radians(),
    })
}

fn parse_start(text: &str) -> Result<PlayStart, String> {
    if let Some(named) = start(text) {
        return Ok(PlayStart {
            latitude_deg: named.latitude_deg,
            longitude_deg: named.longitude_deg,
            heading_deg: named.heading_deg,
            deck_m: named.deck_m,
        });
    }
    let problem = || {
        let names: Vec<&str> = STARTS.iter().map(|start| start.name).collect();
        format!(
            "play is a start ({}) or LAT,LON[,HEADING] in degrees, not {text:?}",
            names.join(", ")
        )
    };
    let numbers: Vec<f64> = text
        .split(',')
        .map(|part| part.trim().parse::<f64>().ok().filter(|n| n.is_finite()))
        .collect::<Option<_>>()
        .ok_or_else(problem)?;
    let (latitude_deg, longitude_deg, heading_deg) = match numbers.as_slice() {
        [latitude, longitude] => (*latitude, *longitude, 0.0),
        [latitude, longitude, heading] => (*latitude, *longitude, *heading),
        _ => return Err(problem()),
    };
    if !(-90.0..=90.0).contains(&latitude_deg) || !(-180.0..=180.0).contains(&longitude_deg) {
        return Err(problem());
    }
    Ok(PlayStart {
        latitude_deg,
        longitude_deg,
        heading_deg,
        deck_m: None,
    })
}

fn parse_time(text: &str) -> Result<WorldTime, String> {
    let problem = || format!("time looks like 2024-09-04T20:30Z, not {text:?}");
    let (date, clock) = text
        .trim_end_matches('Z')
        .split_once('T')
        .ok_or_else(problem)?;
    let number = |part: Option<&str>| part.and_then(|p| p.parse::<u32>().ok());
    let mut date = date.split('-');
    let year = date.next().and_then(|p| p.parse::<i32>().ok());
    let (month, day) = (number(date.next()), number(date.next()));
    let mut clock = clock.split(':');
    let (hour, minute) = (number(clock.next()), number(clock.next()));
    let second = clock.next().map_or(Some(0.0), |p| p.parse::<f64>().ok());
    match (year, month, day, hour, minute, second) {
        (
            Some(year),
            Some(month @ 1..=12),
            Some(day @ 1..=31),
            Some(hour @ 0..=23),
            Some(minute @ 0..=59),
            Some(second),
        ) if (0.0..61.0).contains(&second) => {
            Ok(WorldTime::from_utc(year, month, day, hour, minute, second))
        }
        _ => Err(problem()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_set_by_name() {
        let mut options = EarthOptions::default();
        options.set("view", "pier").unwrap();
        assert!((options.view.position.height_m - 350.0).abs() < 1e-9);
        options.set("view", "34.05, -118.5, 2000, 90, -45").unwrap();
        assert!((options.view.heading_rad - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        options.set("view", "34.05,-118.5,2000").unwrap();
        options.set("time", "2024-12-21T16:05:30Z").unwrap();
        assert_eq!(options.time, WorldTime::from_utc(2024, 12, 21, 16, 5, 30.0));
        options.set("time-rate", "600").unwrap();
        options.set("quality", "ultra").unwrap();
        options.set("fixed-detail", "").unwrap();
        options.set("tour", "").unwrap();
        let config = options.viewer_config();
        assert_eq!(config.tier, Some(QualityTier::Ultra));
        assert!(!config.adaptive_detail && config.tour.is_some());
        assert_eq!(config.time_rate, 600.0);
    }

    #[test]
    fn a_scenario_with_a_start_of_its_own_needs_no_play_option() {
        let mut options = EarthOptions::default();
        options.set("scenario", "sand-landing").unwrap();
        let play = options.play_config().unwrap();
        assert_eq!(play.aloft_m, Some(1500.0));
        assert_eq!(play.build, crate::BUILD);
        assert!(options.viewer_config().play);
        // Elsewhere it begins on the ground, unless said otherwise.
        options.set("play", "beach").unwrap();
        assert_eq!(options.play_config().unwrap().aloft_m, None);
        assert!(options.set("scenario", "nothing").is_err());
    }

    #[test]
    fn play_starts_on_the_ground_at_a_named_start_or_a_position() {
        let mut options = EarthOptions::default();
        assert!(options.play_config().is_none());
        assert!(!options.viewer_config().play);
        assert_eq!(options.viewer_config().voice, VoiceMode::Hold);
        options.set("voice", "open").unwrap();
        assert_eq!(options.viewer_config().voice, VoiceMode::Open);
        assert!(options.set("voice", "loud").is_err());
    }

    #[test]
    fn how_the_world_is_heard_can_be_set() {
        let mut options = EarthOptions::default();
        assert_eq!(options.viewer_config().hearing, Hearing::default());
        for name in ["captions", "mono", "headphones", "no-score"] {
            assert!(EarthOptions::is_switch(name));
            options.set(name, "").unwrap();
        }
        options.set("sound", "night").unwrap();
        options.set("volume", "music=0.5").unwrap();
        let config = options.viewer_config();
        assert!(config.hearing.captions && config.hearing.mono);
        assert_eq!(config.hearing.outlet, Outlet::Headphones);
        assert!(!config.hearing.score);
        assert_eq!(config.hearing.ear, EarRules::night());
        assert_eq!(config.hearing.volumes.music, 0.5);
        assert_eq!(config.hearing.volumes.effects, 1.0);
        assert_eq!(config.fixed_sounds.len(), 1);
        for (name, value) in [
            ("sound", "loud"),
            ("volume", "music"),
            ("volume", "drums=1"),
        ] {
            assert!(options.set(name, value).is_err(), "{name} {value}");
        }
        assert!(options.set("volume", "music=9").is_err());
        options.set("play", "beach").unwrap();
        options.set("scenario", "storm-run").unwrap();
        let scripted = options.play_config().unwrap().scenario;
        assert_eq!(scripted.id, "storm-run");
        assert!(crate::is_webassembly_text(&scripted.script));
        options.set("scenario", "tutorial-swimming").unwrap();
        options.set("arcade", "").unwrap();
        options.set("aloft", "900").unwrap();
        options.set("carry", "bat,rubber-balls:20").unwrap();
        assert!(options.set("carry", "bat:0").is_err() && options.set("carry", "").is_err());
        let play = options.play_config().unwrap();
        assert_eq!(play.scenario.id, "tutorial-swimming");
        assert!(play.arcade);
        assert_eq!(play.aloft_m, Some(900.0));
        assert_eq!(
            play.carries,
            vec![("bat".to_owned(), 1), ("rubber-balls".to_owned(), 20)]
        );
        assert_eq!(play.start_time, options.time);
        assert!(play.rules.is_empty() && !play.record);
        let viewer = options.viewer_config();
        assert!(viewer.play);
        assert!(
            (viewer.start.position.latitude_rad - play.start.latitude_rad).abs() < 1e-12,
            "the camera waits where the player starts"
        );
        options.set("play", "34.02, -118.5, 90").unwrap();
        let play = options.play_config().unwrap();
        assert!((play.heading_rad - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert!((play.start.latitude_rad.to_degrees() - 34.02).abs() < 1e-9);
    }

    #[test]
    fn the_time_the_weather_and_the_rules_reach_the_play_session() {
        let mut options = EarthOptions::default();
        options.set("play", "street").unwrap();
        options.set("time", "2024-02-05T01:54Z").unwrap();
        options.set("time-rate", "240").unwrap();
        options.set("weather", "storm").unwrap();
        options.set("weather-seed", "7").unwrap();
        options
            .add_rules_text("traffic.density 3\nweather.fixed 0\n")
            .unwrap();
        options
            .set("rule", "traffic.density = 2,holiday.house_share=0")
            .unwrap();
        options.record = true;
        let play = options.play_config().unwrap();
        assert_eq!(play.start_time, WorldTime::from_utc(2024, 2, 5, 1, 54, 0.0));
        assert_eq!(play.weather_seed, 7);
        assert!(play.record);
        assert_eq!(play.rules.get("time.speed"), Some(240.0));
        assert_eq!(play.rules.get("traffic.density"), Some(2.0));
        assert_eq!(play.rules.get("holiday.house_share"), Some(0.0));
        assert_eq!(
            play.rules.get("weather.fixed"),
            Some(f64::from(WeatherKind::Storm.number())),
            "the weather named wins over the rule file's"
        );
        assert!(options.add_rules_text("traffic.density = 3").is_err());

        options
            .set_scenario_text(
                "scenario two-steps\ntitle Two steps\nstep travel 5 | Walk.\nstep travel 5 | Walk on.\n",
            )
            .unwrap();
        assert_eq!(options.play_config().unwrap().scenario.steps.len(), 2);
        assert!(options.set_scenario_text("step travel").is_err());
    }

    #[test]
    fn a_saved_game_moves_the_start_and_the_clock_to_its_own() {
        let save = SaveGame {
            world_seconds: 1_707_120_000.0,
            weather_seed: 2024,
            state: "base".to_owned(),
            latitude_rad: 34.02_f64.to_radians(),
            longitude_rad: (-118.5_f64).to_radians(),
            height_m: Some(7.2),
            facing_rad: 90.0_f64.to_radians(),
            health: 0.5,
            money_cents: 4_200,
            belongings: vec![("water".to_owned(), 1)],
            ..SaveGame::default()
        };
        let mut options = EarthOptions::default();
        assert!(options.play_config().is_none());
        options.set_save_bytes(&save.encode()).unwrap();
        let play = options.play_config().unwrap();
        assert_eq!(play.load, Some(save));
        assert!((play.start.latitude_rad.to_degrees() - 34.02).abs() < 1e-9);
        assert!((play.heading_rad.to_degrees() - 90.0).abs() < 1e-9);
        assert_eq!(play.deck_m, Some(7.2));
        assert_eq!(play.start_time.unix_seconds, 1_707_120_000.0);
        assert_eq!(play.weather_seed, 2024);
        assert_eq!(
            options.viewer_config().start_time.unix_seconds,
            1_707_120_000.0
        );

        let before = options.clone();
        assert!(options.set_save_bytes(b"not a save").is_err());
        assert_eq!(options, before);
    }

    #[test]
    fn a_server_is_given_its_part_of_the_map_and_its_neighbours() {
        let mut options = EarthOptions::default();
        options.set("play", "street").unwrap();
        options.set("area", "34.0,-118.6,34.1,-118.5").unwrap();
        options
            .set(
                "neighbour",
                "East=ws://east.example:7778=34.0,-118.5,34.1,-118.4",
            )
            .unwrap();
        options.set("server-key", "42").unwrap();
        let config = options.play_config().unwrap();
        let area = config.area.unwrap();
        assert!(area.contains(34.05_f64.to_radians(), (-118.55_f64).to_radians()));
        assert_eq!(config.neighbours.len(), 1);
        assert_eq!(config.neighbours[0].address, "ws://east.example:7778");
        assert!(
            config.neighbours[0]
                .area
                .contains(34.05_f64.to_radians(), (-118.45_f64).to_radians())
        );
        assert_eq!(options.server_key, 42);
        // South must be south of north, and a key of 0 is no key.
        assert!(options.set("area", "34.1,-118.6,34.0,-118.5").is_err());
        assert!(
            options
                .set("neighbour", "East=34.0,-118.5,34.1,-118.4")
                .is_err()
        );
        assert!(options.set("server-key", "0").is_err());
    }

    #[test]
    fn a_server_goes_on_with_its_world_and_with_nobodys_own_game() {
        let mut options = EarthOptions::default();
        options.set("play", "beach").unwrap();
        let start = options.starts_at();
        let world = SaveGame {
            is_a_servers: true,
            state: "as-built".to_owned(),
            ..SaveGame::default()
        };
        options.set_world_bytes(&world.encode()).unwrap();
        assert_eq!(options.starts_at(), start);
        assert_eq!(options.load, Some(world));
        let own = SaveGame::default().encode();
        let problem = options.set_world_bytes(&own).unwrap_err();
        assert!(problem.contains("somebody's own"), "{problem}");
    }

    #[test]
    fn whoever_steps_in_takes_the_game_they_left_with_them() {
        let mut options = EarthOptions::default();
        options.set("map-style", "terrain").unwrap();
        assert!(options.set("map-style", "marble").is_err());
        assert_eq!(options.viewer_config().style, MapStyle::Terrain);
        let entry = Entry {
            latitude_rad: 34.02_f64.to_radians(),
            longitude_rad: -118.5_f64.to_radians(),
            heading_rad: 1.0,
            world_seconds: 5_000.0,
            weather: None,
            as_left: false,
        };
        let first = options.entered(&entry, None);
        assert!(first.viewer_config().play && first.load.is_none());
        assert_eq!(first.time.unix_seconds, 5_000.0);
        let near = ow_session::SavedCar {
            latitude_rad: 34.021_f64.to_radians(),
            longitude_rad: -118.5_f64.to_radians(),
            height_m: None,
            heading_rad: 0.0,
            health: 1.0,
            look: None,
            fit: Default::default(),
            boot: Vec::new(),
        };
        let left = SaveGame {
            car: Some(near),
            height_m: Some(80.0),
            ..SaveGame::default()
        };
        let again = options.entered(&entry, Some(left.clone())).load.unwrap();
        assert!(again.car.is_some() && again.height_m.is_none());
        assert_eq!(again.latitude_rad, entry.latitude_rad);
        assert_eq!(again.world_seconds, 5_000.0);
        let far = Entry {
            latitude_rad: 34.05_f64.to_radians(),
            ..entry
        };
        // The car they left elsewhere is theirs still, and another waits for them there.
        let elsewhere = options.entered(&far, Some(left.clone()));
        assert!(elsewhere.load.as_ref().unwrap().car.is_some());
        assert!(elsewhere.play_config().unwrap().arrives);
        // A saved game that is gone back to goes on just as it was left.
        let back = Entry {
            as_left: true,
            ..far
        };
        let back = options.entered(&back, Some(left.clone()));
        assert_eq!(back.load, Some(left));
        assert!(!back.play_config().unwrap().arrives);
    }

    #[test]
    fn whoever_asks_for_nothing_in_particular_is_received() {
        let mut plain = EarthOptions::default();
        assert!(!plain.viewer_config().newcomers.welcome, "nobody plays yet");
        plain.set("time", "2024-06-21T19:00Z").unwrap();
        plain.receive_newcomers();
        let newcomers = plain.viewer_config().newcomers;
        assert!(newcomers.welcome && newcomers.start.is_some());
        for (name, value) in [("play", "beach"), ("view", "pier"), ("welcome", "off")] {
            let mut options = EarthOptions::default();
            options.set(name, value).unwrap();
            options.receive_newcomers();
            assert!(!options.viewer_config().newcomers.welcome, "{name}");
        }
        let mut asked = EarthOptions::default();
        asked.set("welcome", "on").unwrap();
        asked.set("view", "pier").unwrap();
        asked.receive_newcomers();
        assert!(asked.viewer_config().newcomers.welcome);
        assert!(asked.set("welcome", "perhaps").is_err());
    }

    #[test]
    fn values_that_make_no_sense_are_reported_and_change_nothing() {
        let mut options = EarthOptions::default();
        let before = options.clone();
        for (name, value) in [
            ("view", "nowhere"),
            ("view", "95,0,100"),
            ("view", "34,-118"),
            ("view", "34,-118,abc"),
            ("time", "yesterday"),
            ("time", "2024-13-01T00:00Z"),
            ("time-rate", "fast"),
            ("quality", "best"),
            ("colour", "blue"),
            ("aloft", "high"),
            ("aloft", "0"),
            ("aloft", "100000"),
            ("play", "the moon"),
            ("play", "34.0"),
            ("play", "91,0"),
            ("scenario", "tutorial-flying"),
            ("weather", "snow"),
            ("weather-seed", "-1"),
            ("rule", "traffic.density"),
            ("rule", "traffic.density=lots"),
            ("rule", "=2"),
        ] {
            assert!(options.set(name, value).is_err(), "{name}={value}");
        }
        assert_eq!(options, before);
    }
}
