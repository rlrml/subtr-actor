//! Whole-replay fixtures for stats on arenas that are not standard Soccar.

use subtr_actor::StatsCollector;

fn parse_replay(path: &str) -> boxcars::Replay {
    let data = std::fs::read(path).unwrap_or_else(|_| panic!("Failed to read replay file: {path}"));
    boxcars::ParserBuilder::new(&data[..])
        .must_parse_network_data()
        .parse()
        .unwrap_or_else(|_| panic!("Failed to parse replay: {path}"))
}

fn collect_strings(value: &serde_json::Value, key: &str, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (name, value) in map {
                match value {
                    serde_json::Value::String(text) if name == key => out.push(text.clone()),
                    _ => collect_strings(value, key, out),
                }
            }
        }
        serde_json::Value::Array(values) => {
            for value in values {
                collect_strings(value, key, out);
            }
        }
        _ => {}
    }
}

fn kickoff_spawn_positions(path: &str) -> Vec<String> {
    let stats = StatsCollector::with_builtin_module_names(["kickoff"])
        .unwrap()
        .get_stats(&parse_replay(path))
        .unwrap();
    let mut spawns = Vec::new();
    collect_strings(
        &serde_json::to_value(&stats).unwrap(),
        "spawn_position",
        &mut spawns,
    );
    spawns
}

#[test]
fn kickoff_spawns_are_recognized_in_hoops_and_dropshot() {
    for path in [
        "assets/arena-hoops-dunk-house.replay",
        "assets/replay-format-2026-06-19-v868-32-net11-dropshot-breakout.replay",
    ] {
        let spawns = kickoff_spawn_positions(path);
        assert!(!spawns.is_empty(), "{path}: no kickoff players");
        assert!(
            spawns.iter().all(|spawn| spawn != "unknown"),
            "{path}: {spawns:?}"
        );
        assert!(
            spawns.iter().any(|spawn| spawn == "center"),
            "{path}: {spawns:?}"
        );
    }
}
