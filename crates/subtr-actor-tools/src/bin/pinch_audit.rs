//! Audit pinch detection across replays.
//!
//! Prints every pinch event with its surface, ball speeds, and position so
//! candidate thresholds can be checked against real play.

use std::collections::HashMap;

use anyhow::Context;
use clap::Parser;
use subtr_actor::{EventPayload, PlayerId, ReplayMeta, StatsTimelineCollector};

#[derive(Debug, Parser)]
#[command(about = "Audit pinch detection across replays.")]
struct Args {
    replays: Vec<String>,
}

fn main() -> anyhow::Result<()> {
    for replay in Args::parse().replays {
        if let Err(error) = audit(&replay) {
            eprintln!("{replay}: {error:?}");
        }
    }
    Ok(())
}

fn audit(replay: &str) -> anyhow::Result<()> {
    let data = std::fs::read(replay).with_context(|| format!("reading {replay}"))?;
    let parsed = boxcars::ParserBuilder::new(&data[..])
        .must_parse_network_data()
        .parse()
        .with_context(|| format!("parsing {replay}"))?;
    let timeline = StatsTimelineCollector::new()
        .get_legacy_replay_stats_timeline(&parsed)
        .map_err(|error| anyhow::anyhow!("failed to build stats timeline: {error:?}"))?;
    let names = player_name_map(&timeline.replay_meta);
    let name = replay.rsplit('/').next().unwrap_or(replay);
    for event in &timeline.events.events {
        let EventPayload::Pinch(pinch) = &event.payload else {
            continue;
        };
        let [x, y, z] = pinch.ball_position;
        println!(
            "{name} frame={} t={:.2} player={} teammate={} surface={:?} in={:.0} out={:.0} ball=[{x:.0},{y:.0},{z:.0}]",
            pinch.frame,
            pinch.time,
            player_name(&names, &pinch.player),
            pinch
                .teammate
                .as_ref()
                .map_or_else(|| "-".to_owned(), |teammate| player_name(&names, teammate)),
            pinch.surface,
            pinch.incoming_ball_speed,
            pinch.ball_speed,
        );
    }
    Ok(())
}

fn player_name_map(meta: &ReplayMeta) -> HashMap<String, String> {
    meta.team_zero
        .iter()
        .chain(meta.team_one.iter())
        .map(|player| (format!("{:?}", player.remote_id), player.name.clone()))
        .collect()
}

fn player_name(names: &HashMap<String, String>, player_id: &PlayerId) -> String {
    let key = format!("{player_id:?}");
    names.get(&key).cloned().unwrap_or(key)
}
