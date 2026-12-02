use super::{
    ComputedComparableStats, build_actual_comparable_stats, compute_comparable_stats,
    raw_boost_amount_as_comparable_units,
};
use subtr_actor::*;

#[derive(Default)]
struct ReferenceReplayMetaCollector {
    replay_meta: Option<ReplayMeta>,
}

impl Collector for ReferenceReplayMetaCollector {
    fn process_frame(
        &mut self,
        _processor: &dyn ProcessorView,
        _frame: &boxcars::Frame,
        _frame_number: usize,
        _current_time: f32,
    ) -> SubtrActorResult<TimeAdvance> {
        Ok(TimeAdvance::NextFrame)
    }

    fn finish_replay(&mut self, processor: &dyn ProcessorView) -> SubtrActorResult<()> {
        self.replay_meta = Some(processor.get_replay_meta()?);
        Ok(())
    }
}

fn collect_final_replay_meta(replay: &boxcars::Replay) -> SubtrActorResult<ReplayMeta> {
    ReferenceReplayMetaCollector::default()
        .process_replay(replay)?
        .replay_meta
        .ok_or_else(|| SubtrActorError::new(SubtrActorErrorVariant::NoNetworkFrames))
}

fn workspace_asset_path(path: &str) -> String {
    format!("{}/../../assets/{path}", env!("CARGO_MANIFEST_DIR"))
}

fn parse_replay(path: &str) -> boxcars::Replay {
    let data = std::fs::read(path).unwrap_or_else(|_| panic!("Failed to read replay file: {path}"));
    boxcars::ParserBuilder::new(&data)
        .must_parse_network_data()
        .always_check_crc()
        .parse()
        .unwrap_or_else(|_| panic!("Failed to parse replay file: {path}"))
}

fn compute_comparable_stats_reference(
    replay: &boxcars::Replay,
) -> SubtrActorResult<ComputedComparableStats> {
    let replay_meta = collect_final_replay_meta(replay)?;
    let graph = stats::analysis_graph::collect_builtin_analysis_graph_for_replay(
        replay,
        [
            "match_stats",
            "boost",
            "movement",
            "positioning",
            "demo",
            "powerslide",
            "stats_projection",
        ],
    )?;

    Ok(ComputedComparableStats {
        replay_meta,
        projection: graph
            .state::<stats::analysis_graph::StatsProjectionState>()
            .cloned()
            .unwrap_or_default(),
    })
}

#[test]
fn test_raw_boost_amount_conversion_matches_percent_scale() {
    assert_eq!(raw_boost_amount_as_comparable_units(255.0), 100.0);
    assert!((raw_boost_amount_as_comparable_units(30.6) - 12.0).abs() < 0.1);
    assert!((raw_boost_amount_as_comparable_units(510.0) - 200.0).abs() < 0.1);
}

#[test]
fn comparable_stats_collector_matches_reference_bundle() {
    let replay = parse_replay(&workspace_asset_path(
        "replay-format-2025-06-10-v868-32-net10-replicated-boost.replay",
    ));
    let combined_start = std::time::Instant::now();
    let combined =
        compute_comparable_stats(&replay).expect("combined comparable stats should succeed");
    let combined_duration = combined_start.elapsed();
    let reference_start = std::time::Instant::now();
    let reference = compute_comparable_stats_reference(&replay)
        .expect("reference comparable stats should succeed");
    let reference_duration = reference_start.elapsed();

    eprintln!("combined={combined_duration:?} reference={reference_duration:?}");

    let actual = build_actual_comparable_stats(&combined);
    let expected = build_actual_comparable_stats(&reference);

    assert_eq!(actual, expected);
}
