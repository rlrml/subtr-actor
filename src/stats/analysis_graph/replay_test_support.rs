use std::path::Path;

use super::*;
use crate::stats::calculators::{FrameInput, ReplayFrameInputBuilder};
use crate::{ProcessorView, ReplayProcessor, TimeAdvance};

pub(crate) fn parse_test_replay(path: &str) -> boxcars::Replay {
    let replay_path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    let data = std::fs::read(&replay_path)
        .unwrap_or_else(|_| panic!("Failed to read replay file: {}", replay_path.display()));
    boxcars::ParserBuilder::new(&data[..])
        .must_parse_network_data()
        .parse()
        .unwrap_or_else(|_| panic!("Failed to parse replay: {}", replay_path.display()))
}

/// Evaluates every graph on the first `max_frames` frames of `replay`, calling
/// `after_frame` once they have all seen the frame.
pub(crate) fn drive_graphs(
    replay: &boxcars::Replay,
    graphs: &mut [AnalysisGraph],
    max_frames: usize,
    mut after_frame: impl FnMut(&mut [AnalysisGraph], &FrameInput),
) {
    let mut builder = ReplayFrameInputBuilder::default();
    let mut last_time = None;
    let mut player_count = None;
    let mut frames = 0;
    let mut collector = |processor: &dyn ProcessorView,
                         _frame: &boxcars::Frame,
                         frame_number: usize,
                         time: f32|
     -> SubtrActorResult<TimeAdvance> {
        if frames == max_frames {
            return Ok(TimeAdvance::NextFrame);
        }
        frames += 1;
        if player_count != Some(processor.player_count()) {
            let meta = processor.get_replay_meta()?;
            for graph in graphs.iter_mut() {
                graph.on_replay_meta(&meta)?;
            }
            player_count = Some(processor.player_count());
        }
        let dt = last_time.map_or(0.0, |last: f32| (time - last).max(0.0));
        last_time = Some(time);
        let input = builder.aggregate(processor, frame_number, time, dt);
        for graph in graphs.iter_mut() {
            graph.evaluate_with_state(&input)?;
        }
        after_frame(graphs, &input);
        Ok(TimeAdvance::NextFrame)
    };
    ReplayProcessor::new(replay)
        .expect("replay processor should build")
        .process(&mut collector)
        .expect("replay should process");
}
