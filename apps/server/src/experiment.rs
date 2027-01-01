//! `earth-server --experiment NAME`: runs an experiment on the simulated town and writes its
//! tables.

use crate::{DEFAULT_TILES, STEPS_A_SECOND};
use earth_composition::experiments::{Experiment, Lab, Results, run_experiment};
use earth_composition::{BUILD, EarthOptions, HeadlessAdapters, InlineTasks, Scripts};
use earth_geodata_pack::open_tiles;
use earth_places::experiments::{SHIPPED, shipped_experiment};
use earth_platform_native::{FileStorage, StderrTelemetry};
use ow_port_telemetry::Severity;
use std::io::Write;
use std::num::NonZeroUsize;
use std::path::Path;

/// The folder the folders of tables are put in, unless `--out` says otherwise.
const DEFAULT_OUT: &str = "results";
/// How to call it.
pub const USAGE: &str = "\
usage: earth-server --experiment NAME|FILE [--out FOLDER] [--cores N]
                    [--runs N] [--seed N] [--steps 20|30|60]
                    [--physics rapier|avian|jolt] [--tiles FOLDER]
                    [--rule NAME=VALUE]... [--rules FILE]
       earth-server --list-experiments

Lives through a part of the town many times over with nothing drawn, changes what
the experiment says from one time to the next, and writes what it counted:
  rows.csv      every stretch of time of every run
  summary.csv   each measurement in each setting, with how sure it is
  columns.csv   what the columns are, and their units
  about.txt     what was run, and with which build
  --out FOLDER  where a folder with the tables is made (results)
  --cores N     how many runs go on at once (as many as the machine has cores).
                The tables do not depend on it
  --runs N      how often each setting is lived through
  --seed N      the seed of the first run
  --steps N     how many steps a second the world goes (20)
";

/// What was asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    experiment: Experiment,
    lab: Lab,
    out: String,
    tiles: String,
}

fn whole<T: std::str::FromStr>(name: &str, text: &str) -> Result<T, String> {
    text.parse()
        .map_err(|_| format!("{name}: {text} is not a whole number from 1"))
}

/// The experiment that ships under a name, or the one in a file.
fn read(named: &str) -> Result<Experiment, String> {
    if let Some(experiment) = shipped_experiment(named) {
        return Ok(experiment);
    }
    let names: Vec<&str> = SHIPPED.iter().map(|(name, _)| *name).collect();
    let text = std::fs::read_to_string(named).map_err(|error| {
        format!(
            "{named} is neither a file ({error}) nor one of {}",
            names.join(", ")
        )
    })?;
    Experiment::parse(&text).map_err(|error| format!("{named}: {error}"))
}

/// Reads what is asked for.
pub fn asked(arguments: &[String]) -> Result<Asked, String> {
    let mut experiment = None;
    let (mut runs, mut seed) = (None, None);
    let mut lab = Lab::default();
    let mut options = EarthOptions::default();
    let (mut out, mut tiles) = (DEFAULT_OUT.to_owned(), DEFAULT_TILES.to_owned());
    let mut rest = arguments.iter();
    while let Some(name) = rest.next() {
        let value = rest.next().ok_or_else(|| format!("{name} needs a value"))?;
        match name.as_str() {
            "--experiment" => experiment = Some(read(value)?),
            "--out" => out.clone_from(value),
            "--tiles" => tiles.clone_from(value),
            "--cores" => lab.cores = whole::<NonZeroUsize>(name, value)?,
            "--runs" => runs = Some(whole::<NonZeroUsize>(name, value)?),
            "--seed" => seed = Some(whole::<u32>(name, value)?),
            "--steps" => {
                let steps = whole::<u32>(name, value)?;
                if !STEPS_A_SECOND.contains(&steps) {
                    return Err(format!("--steps: {steps} is not 20, 30 or 60"));
                }
                lab.ticks_a_second = f64::from(steps);
            }
            "--rules" => {
                let text = std::fs::read_to_string(value)
                    .map_err(|error| format!("--rules: {value}: {error}"))?;
                options
                    .add_rules_text(&text)
                    .map_err(|problem| format!("--rules: {value}: {problem}"))?;
            }
            "--rule" | "--physics" => options
                .set(name.trim_start_matches('-'), value)
                .map_err(|problem| format!("{name}: {problem}"))?,
            other => return Err(format!("{other} is not for an experiment")),
        }
    }
    let mut experiment = experiment.ok_or("--experiment needs a name or a file")?;
    if let Some(runs) = runs {
        experiment.runs = u32::try_from(runs.get()).unwrap_or(u32::MAX);
    }
    experiment.seed = seed.unwrap_or(experiment.seed);
    if let Some(problem) = experiment.problem() {
        return Err(problem);
    }
    lab.physics = options.physics;
    lab.rules = options.rules;
    Ok(Asked {
        experiment,
        lab,
        out,
        tiles,
    })
}

/// Says which experiments ship, and what each is about.
pub fn list() {
    for experiment in SHIPPED
        .iter()
        .filter_map(|(name, _)| shipped_experiment(name))
    {
        let about = experiment.about.join("\n    ");
        let (settings, runs) = (experiment.settings(), experiment.runs);
        let _ = writeln!(
            std::io::stdout(),
            "{}: {}\n    {about}\n    {settings} settings, {runs} runs of each",
            experiment.id,
            experiment.title
        );
    }
}

/// Runs the experiment, writes its tables and says what came out.
pub fn run(asked: &Asked) -> Result<(), String> {
    let Asked {
        experiment, lab, ..
    } = asked;
    let trials = experiment.trials().len();
    let _ = writeln!(
        std::io::stderr(),
        "{}: {trials} runs, {} at once",
        experiment.id,
        lab.cores.get().min(trials)
    );
    let adapters = || HeadlessAdapters {
        tiles: open_tiles(&asked.tiles, |folder| {
            Box::new(FileStorage::read_only(folder))
        }),
        telemetry: Box::new(StderrTelemetry::new(Severity::Warning)),
        script: Box::new(Scripts::new()),
        // Every run has a core to itself and makes its own ground there.
        task: Box::new(InlineTasks::new()),
    };
    let results = run_experiment(experiment, lab, &adapters, &|done| {
        let _ = writeln!(std::io::stderr(), "{done} of {trials} runs are over");
    })?;
    let folder = Path::new(&asked.out).join(&experiment.id);
    write(&folder, &results, lab)?;
    let _ = writeln!(std::io::stdout(), "{}", told(&results));
    let _ = writeln!(std::io::stdout(), "the tables are in {}", folder.display());
    Ok(())
}

fn write(folder: &Path, results: &Results, lab: &Lab) -> Result<(), String> {
    let fault = |error: std::io::Error| format!("{}: {error}", folder.display());
    std::fs::create_dir_all(folder).map_err(fault)?;
    let experiment = &results.experiment;
    let about = format!(
        "{}\n{}\n\nbuild {BUILD}\nphysics {}\nsteps a second {}\nruns of each setting {}\n\
         seed of the first run {}\nrules laid under those of the experiment:\n{}",
        experiment.title,
        experiment.about.join("\n"),
        lab.physics.name(),
        lab.ticks_a_second,
        experiment.runs,
        experiment.seed,
        lab.rules.to_text()
    );
    for (name, text) in [
        ("rows.csv", results.rows_csv()),
        ("summary.csv", results.summary_csv()),
        ("columns.csv", results.columns_csv()),
        ("about.txt", about),
    ] {
        std::fs::write(folder.join(name), text).map_err(fault)?;
    }
    Ok(())
}

/// What came out, for somebody to read: a line for each measurement in each setting.
fn told(results: &Results) -> String {
    let experiment = &results.experiment;
    let columns = experiment.columns();
    let mut lines = vec![experiment.title.clone()];
    let mut setting = None;
    for sum in results.summaries() {
        if setting != Some(sum.setting) {
            setting = Some(sum.setting);
            let values = experiment.values_in(sum.setting);
            let varied = experiment.varied.iter().zip(values);
            let named: Vec<String> = varied
                .map(|(varied, (value, _))| format!("{} {value}", varied.name))
                .collect();
            lines.push(named.join(", "));
        }
        let Some(column) = columns.get(sum.column) else {
            continue;
        };
        let sure = sum.between.map_or(String::new(), |(low, high)| {
            format!(" ({low:.2} to {high:.2})")
        });
        let change = sum.change.as_ref().map_or(String::new(), |change| {
            let sure = change.between.map_or(String::new(), |(low, high)| {
                format!(" ({low:+.2} to {high:+.2})")
            });
            format!(", against the first {:+.2}{sure}", change.mean)
        });
        lines.push(format!(
            "  {:<28} {:>9.2}{sure}{change}",
            column.name, sum.mean
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(list: &[&str]) -> Result<Asked, String> {
        let list: Vec<String> = list.iter().map(|text| (*text).to_owned()).collect();
        asked(&list)
    }

    #[test]
    fn what_is_asked_for_is_read() {
        let asked = read(&[
            "--experiment",
            "pier-crowd",
            "--cores",
            "3",
            "--runs",
            "2",
            "--seed",
            "9",
            "--steps",
            "30",
            "--physics",
            "avian",
            "--out",
            "elsewhere",
        ])
        .unwrap();
        assert_eq!((asked.experiment.runs, asked.experiment.seed), (2, 9));
        assert_eq!(asked.lab.cores.get(), 3);
        assert_eq!(asked.lab.ticks_a_second, 30.0);
        assert_eq!(asked.lab.physics.name(), "avian");
        assert_eq!(asked.out, "elsewhere");
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        for wrong in [
            &["--cores", "2"][..],
            &["--experiment"],
            &["--experiment", "no-such-one"],
            &["--experiment", "pier-crowd", "--cores", "0"],
            &["--experiment", "pier-crowd", "--runs", "0"],
            &["--experiment", "pier-crowd", "--steps", "25"],
            &["--experiment", "pier-crowd", "--frames", "5"],
        ] {
            assert!(read(wrong).is_err(), "{wrong:?}");
        }
    }
}
