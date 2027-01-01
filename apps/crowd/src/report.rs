//! What a crowd found out about a server.

use crate::doings::Mind;
use ow_runtime::LightPlayer;
use std::collections::BTreeMap;

/// The longest anybody may hear nothing of the world, in seconds: past this others stop and
/// jump on a whole client's screen.
const SILENCE_MOST_S: f64 = 0.5;
/// The least share of the ticks a server means to make that it may make.
const TICKS_LEAST_SHARE: f64 = 0.95;
/// The most often a player may hold something other than the server believes, as a share of the
/// times it was compared. Nothing is lost on the way on this computer, but what is on its way
/// while it is asked about differs.
const DIFFERENT_MOST_SHARE: f64 = 0.02;

/// One line for each player and then what they have in common.
pub(crate) fn lines(players: &[(LightPlayer, Mind)], all_in_s: f64) -> Vec<String> {
    let mut lines = vec![format!(
        "{:<10} {:<6} {:>7} {:>7} {:>9} {:>10} {:>6}  {}",
        "player", "about", "went m", "kB/s", "updates/s", "silent ms", "held", "now"
    )];
    let mut kinds: BTreeMap<&str, f64> = BTreeMap::new();
    let (mut total, mut most, mut silence_s) = (0.0, 0.0_f64, 0.0_f64);
    for (player, mind) in players {
        let seen = player.measures();
        let seconds = seen.seconds.max(0.001);
        let bytes_s = seen.bytes as f64 / seconds;
        total += bytes_s;
        most = most.max(bytes_s);
        silence_s = silence_s.max(seen.longest_silence_s);
        for (kind, bytes) in &seen.bytes_by_kind {
            *kinds.entry(kind).or_default() += *bytes as f64 / seconds;
        }
        let now = player.ended().map_or_else(
            || {
                let status = player.status();
                status.map_or("nowhere", |status| status.activity.words())
            },
            |_| "gone",
        );
        lines.push(format!(
            "{:<10} {:<6} {:>7.0} {:>7.1} {:>9.1} {:>10.0} {:>6}  {now}",
            player.name(),
            mind.doing.name(),
            seen.went_m,
            bytes_s / 1_000.0,
            seen.updates as f64 / seconds,
            seen.longest_silence_s * 1_000.0,
            seen.most_held,
        ));
    }
    let many = players.len().max(1) as f64;
    lines.push(format!(
        "{} players, all in after {all_in_s:.1} s; {:.1} kB/s each, {:.1} at most, {:.0} together; \
         {:.1} of {:.0} ticks a second; longest silence {:.0} ms",
        players.len(),
        total / many / 1_000.0,
        most / 1_000.0,
        total / 1_000.0,
        ticks_a_second(players),
        ticks_meant(players),
        silence_s * 1_000.0,
    ));
    let of_kinds: Vec<String> = (kinds.iter())
        .map(|(kind, bytes_s)| format!("{kind} {:.2}", bytes_s / many / 1_000.0))
        .collect();
    lines.push(format!("kB/s each: {}", of_kinds.join(", ")));
    let (same, different) = compared(players);
    lines.push(format!(
        "of what players hold, {same} checksums were the server's and {different} were not"
    ));
    lines
}

/// How many ticks a second the server made, as the players heard of them.
fn ticks_a_second(players: &[(LightPlayer, Mind)]) -> f64 {
    let most = (players.iter()).map(|(player, _)| {
        let seen = player.measures();
        seen.ticks as f64 / seen.seconds.max(0.001)
    });
    most.fold(0.0, f64::max)
}

/// How many ticks a second the server means to make.
fn ticks_meant(players: &[(LightPlayer, Mind)]) -> f64 {
    let meant = players.iter().map(|(player, _)| player.measures().tick_hz);
    meant.fold(0.0, f64::max)
}

/// How often players held what the server said they should, and how often not.
fn compared(players: &[(LightPlayer, Mind)]) -> (u64, u64) {
    let all = players
        .iter()
        .map(|(player, _)| player.measures().agreement);
    all.fold((0, 0), |(same, different), one| {
        (same + one.same, different + one.different)
    })
}

/// Whether the server kept up with everyone.
pub(crate) fn verdict(players: &[(LightPlayer, Mind)]) -> Result<(), String> {
    if let Some((player, why)) =
        (players.iter()).find_map(|(player, _)| Some((player, player.ended()?)))
    {
        return Err(format!("{} was lost: {why}", player.name()));
    }
    let ticks = ticks_a_second(players);
    let meant = ticks_meant(players);
    if ticks < meant * TICKS_LEAST_SHARE {
        return Err(format!(
            "the server made only {ticks:.1} of {meant:.0} ticks a second"
        ));
    }
    let (same, different) = compared(players);
    if different as f64 > (same + different) as f64 * DIFFERENT_MOST_SHARE {
        return Err(format!(
            "players held something other than the server believed {different} times of {}",
            same + different
        ));
    }
    let silent =
        (players.iter()).find(|(player, _)| player.measures().longest_silence_s > SILENCE_MOST_S);
    if let Some((player, _)) = silent {
        return Err(format!(
            "{} heard nothing for {:.2} s",
            player.name(),
            player.measures().longest_silence_s
        ));
    }
    Ok(())
}
