//! What was measured of the client, read.
//!
//! `earth-speed compare BEFORE AFTER` holds the runs of one version against those of another,
//! way by way, and fails if the later one is slower or takes more memory. Both files are made
//! with `earth-client --flight FILE --speed-file FILE`, on one machine, by turns.
//! `earth-speed soak FILE` says whether anything grew in a run of hours that should not,
//! from what `earth-client --soak HOURS --soak-file FILE` or `earth-server --soak-file FILE` wrote.
//! On a server the time of a step goes with what the players are at and with what else the
//! machine does, so `--frame MS` gives it more room. `earth-speed history FILE...`
//! prints one line for each way in each file, to be kept from version to version.

use ow_speed::{Margins, SoakLimits, SoakLog, SpeedRecord, compare, read_records};
use std::io::Write;
use std::process::ExitCode;

const USAGE: &str = "usage: earth-speed compare BEFORE AFTER [--whole SPAN]\n       \
                     earth-speed soak FILE [--frame MS]\n       earth-speed history FILE...";
/// The span a version passes or fails by: all the game does in a frame, without the drawing.
const WHOLE: &str = "game.frame";
/// The gauge of the program's memory, by which it passes or fails too.
const MEMORY: &str = "memory.megabytes";
/// The share by which anything may grow over a run of hours.
const GROWTH: f64 = 0.10;
/// The time of a frame, and by how many milliseconds it may grow if nothing else is said.
const FRAME: (&str, f64) = ("frame.ms", 0.3);
/// What may not grow over a run of hours, and how much growth is none, each in its own unit.
const WATCHED: &[(&str, f64)] = &[
    (MEMORY, 60.0),
    FRAME,
    ("server.entities", 30.0),
    ("terrain.megabytes", 30.0),
    ("built.megabytes", 30.0),
    ("flora.megabytes", 15.0),
    ("world.bodies", 300.0),
    ("world.crafts", 20.0),
    ("world.damage_records", 200.0),
    ("world.loose_things", 60.0),
];

fn records(file: &str) -> Result<Vec<SpeedRecord>, String> {
    let text = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
    let records = read_records(&text).map_err(|error| format!("{file}: {error}"))?;
    match records.is_empty() {
        true => Err(format!("{file}: there is no run in it")),
        false => Ok(records),
    }
}

/// What came of something: the words for it, and whether all is well.
type Outcome = Result<(String, bool), String>;

fn compared(before: &[SpeedRecord], after: &[SpeedRecord], whole: &str) -> Outcome {
    let machine = |records: &[SpeedRecord]| records.first().map(|one| one.machine.clone());
    let all = || before.iter().chain(after);
    if all().any(|record| Some(&record.machine) != machine(before).as_ref()) {
        return Err("the runs are not all of one machine, so their times say nothing".to_owned());
    }
    let found = compare(before, after, whole, &[MEMORY], &Margins::default());
    if !found.iter().any(|one| one.what.starts_with(whole)) {
        return Err(format!("no way was gone by both that has {whole} in it"));
    }
    let mut text = format!(
        "{:<18}{:<34}{:>10}{:>10}\n",
        "way", "what", "before", "after"
    );
    for one in &found {
        text.push_str(&one.line());
        text.push('\n');
    }
    let is_well = !found.iter().any(|one| one.fails());
    text.push_str(if is_well {
        "The later version is no slower and takes no more memory.\n"
    } else {
        "The later version is WORSE where it says so.\n"
    });
    Ok((text, is_well))
}

/// Whether anything grew in `log`, where a frame may take `frame_ms` milliseconds longer.
fn soaked(log: &SoakLog, frame_ms: f64) -> Outcome {
    let limits = SoakLimits {
        share: GROWTH,
        watched: (WATCHED.iter())
            .map(|(name, room)| {
                let room = if *name == FRAME.0 { frame_ms } else { *room };
                ((*name).to_owned(), room)
            })
            .collect(),
    };
    let grown = log
        .growth(&limits)
        .ok_or("the run is too short to say whether anything grows")?;
    if grown.is_empty() {
        return Err("nothing that is watched is in the log".to_owned());
    }
    let mut text = format!(
        "{} minutes; the lowest in the second quarter and in the last\n",
        log.minutes.len()
    );
    for one in &grown {
        text.push_str(&format!(
            "{:<24}{:>12.2}{:>12.2}  {}\n",
            one.name,
            one.from,
            one.to,
            if one.is_too_much { "GROWS" } else { "holds" }
        ));
    }
    Ok((text, !grown.iter().any(|one| one.is_too_much)))
}

/// One line for every run: what it was of, and the numbers a later look needs.
fn history(records: &[SpeedRecord]) -> String {
    let lines = records.iter().filter_map(|record| {
        let whole = record.spans.get(WHOLE)?;
        let memory = record.gauges.get(MEMORY).map_or(0.0, |sum| sum.most);
        Some(format!(
            "{} | {} | {:.2} | {:.2} | {:.2} | {:.0} | {}\n",
            record.version, record.run, whole.half, whole.p95, whole.p99, memory, record.machine
        ))
    });
    lines.collect()
}

fn run(arguments: &[String]) -> Outcome {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["compare", before, after] => compared(&records(before)?, &records(after)?, WHOLE),
        ["compare", before, after, "--whole", whole] => {
            compared(&records(before)?, &records(after)?, whole)
        }
        ["soak", file, how @ ..] => {
            let frame_ms = match how {
                [] => FRAME.1,
                ["--frame", ms] => ms.parse().map_err(|_| USAGE.to_owned())?,
                _ => return Err(USAGE.to_owned()),
            };
            let text = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
            let log = SoakLog::read(&text).map_err(|error| format!("{file}: {error}"))?;
            soaked(&log, frame_ms)
        }
        ["history", files @ ..] if !files.is_empty() => {
            let mut text =
                "version | way | half ms | 95% ms | 99% ms | memory MB | machine\n".to_owned();
            for file in files {
                text.push_str(&history(&records(file)?));
            }
            Ok((text, true))
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok((text, is_well)) => {
            let _ = write!(std::io::stdout(), "{text}");
            if is_well {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}");
            // Another number than that of a version that is worse.
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_speed::{Measured, SoakMinute};

    fn runs(frame_ms: f64, memory: f64, machine: &str) -> Vec<SpeedRecord> {
        let one = |more: u32| {
            let mut measured = Measured::default();
            for _ in 0..100 {
                measured.span(WHOLE, frame_ms + f64::from(more) * 0.05, 0.0);
            }
            measured.gauge(MEMORY, memory, 0.0);
            SpeedRecord::new("1", machine, "coast", &[&measured])
        };
        (0..3).map(one).collect()
    }

    #[test]
    fn a_slower_or_larger_version_fails() {
        let before = runs(5.0, 900.0, "a");
        let is_well = |after: &[SpeedRecord]| compared(&before, after, WHOLE).unwrap().1;
        assert!(is_well(&runs(5.2, 910.0, "a")));
        assert!(is_well(&runs(3.0, 700.0, "a")));
        assert!(!is_well(&runs(6.0, 900.0, "a")));
        assert!(!is_well(&runs(5.0, 1_000.0, "a")));
        assert!(compared(&before, &runs(5.0, 900.0, "b"), WHOLE).is_err());
        assert!(compared(&before, &before, "no such span").is_err());
        assert!(history(&before).starts_with("1 | coast | 5.0"));
    }

    #[test]
    fn a_run_whose_memory_grows_fails() {
        let log = |growth: f64| SoakLog {
            minutes: (0..60)
                .map(|minute| SoakMinute {
                    minute: minute + 1,
                    values: [(MEMORY.to_owned(), 900.0 + growth * f64::from(minute))].into(),
                })
                .collect(),
        };
        assert!(soaked(&log(0.5), 0.3).unwrap().1);
        assert!(!soaked(&log(5.0), 0.3).unwrap().1);
        assert!(soaked(&SoakLog::default(), 0.3).is_err());
    }
}
