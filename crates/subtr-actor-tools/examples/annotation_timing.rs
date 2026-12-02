//! Times the replay passes the BakkesMod plugin runs for replay annotations.
use std::time::Instant;
use subtr_actor::{StatsTimelineCollector, StatsTimelineEventCollector};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("replay path");
    let started = Instant::now();
    let bytes = std::fs::read(&path)?;
    let replay = boxcars::ParserBuilder::new(&bytes)
        .must_parse_network_data()
        .on_error_check_crc()
        .parse()?;
    println!("parse: {:.2}s", started.elapsed().as_secs_f32());
    let started = Instant::now();
    let timeline = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&replay)
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    println!(
        "event scaffold: {:.2}s ({} events)",
        started.elapsed().as_secs_f32(),
        timeline.events.events.len()
    );
    let started = Instant::now();
    let legacy = StatsTimelineCollector::new()
        .get_legacy_replay_stats_timeline(&replay)
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    println!(
        "legacy frames: {:.2}s ({} frames)",
        started.elapsed().as_secs_f32(),
        legacy.frames.len()
    );
    Ok(())
}
