//! Dumps stats-timeline events for selected streams as JSON lines.
//! Usage: timeline_events_dump <replay> [stream ...]
use subtr_actor::StatsTimelineEventCollector;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("replay path");
    let streams: Vec<String> = args.collect();
    let bytes = std::fs::read(&path)?;
    let replay = boxcars::ParserBuilder::new(&bytes)
        .must_parse_network_data()
        .on_error_check_crc()
        .parse()?;
    let timeline = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&replay)
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    for event in &timeline.events.events {
        if streams.is_empty() || streams.iter().any(|stream| stream == &event.meta.stream) {
            println!("{}", serde_json::to_string(event)?);
        }
    }
    Ok(())
}
