//! Experiments on the simulated town: every trial of one is lived through on a headless
//! server of its own, as many at once as there are processor cores for.

use crate::{HeadlessAdapters, PhysicsChoice};
use ow_geo::Geodetic;
use ow_rules::RuleSet;
use ow_runtime::play::PlayConfig;
use ow_runtime::play::experiment::{TICKS_A_SECOND, run_all};
pub use ow_scenario::experiment::{Experiment, Results};
use std::num::NonZeroUsize;

/// How the trials of an experiment are gone through.
#[derive(Debug, Clone, PartialEq)]
pub struct Lab {
    /// How many go on at once. The tables are the same however many that is.
    pub cores: NonZeroUsize,
    /// What simulates bodies.
    pub physics: PhysicsChoice,
    /// How many times a second the world goes a step on.
    pub ticks_a_second: f64,
    /// Rules laid under those of the experiment.
    pub rules: RuleSet,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            cores: std::thread::available_parallelism().unwrap_or(NonZeroUsize::MIN),
            physics: PhysicsChoice::default(),
            ticks_a_second: TICKS_A_SECOND,
            rules: RuleSet::new(),
        }
    }
}

/// Lives through every trial of an experiment and gives what was counted in each, in the order
/// of the trials. `adapters` makes what one trial needs, and `done` hears after each how many
/// there have been.
///
/// # Errors
///
/// Gives the first thing that kept a trial from being run; no other is begun after it.
pub fn run_experiment(
    experiment: &Experiment,
    lab: &Lab,
    adapters: &(dyn Fn() -> HeadlessAdapters + Sync),
    done: &(dyn Fn(usize) + Sync),
) -> Result<Results, String> {
    let world = || (adapters().server_ports(lab.physics), config(lab));
    run_all(experiment, (lab.cores, lab.ticks_a_second), &world, done)
}

/// The world an experiment goes on in, before it says where and by what rules.
fn config(lab: &Lab) -> PlayConfig {
    let mut config = PlayConfig::free_play(Geodetic::from_degrees(0.0, 0.0, 0.0), 0.0);
    crate::options::place_world(&mut config, true);
    config.build = crate::BUILD.to_owned();
    config.rules = lab.rules.clone();
    config
}
