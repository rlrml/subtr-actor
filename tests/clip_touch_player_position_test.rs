//! A touch's `player_position` is the car at contact; crediting the ball's
//! later travel to the touch must not move it.

mod common;

use std::collections::HashMap;

use subtr_actor::stats::analysis_graph::{
    AnalysisNodeCollector, graph_with_builtin_analysis_nodes,
};
use subtr_actor::*;

struct EmittedTouchPositions {
    analysis: AnalysisNodeCollector,
    emitted: HashMap<(usize, String), Option<[f32; 3]>>,
}

impl Collector for EmittedTouchPositions {
    fn process_frame(
        &mut self,
        processor: &dyn ProcessorView,
        frame: &boxcars::Frame,
        frame_number: usize,
        current_time: f32,
    ) -> SubtrActorResult<TimeAdvance> {
        let advance = self
            .analysis
            .process_frame(processor, frame, frame_number, current_time)?;
        let touch = self
            .analysis
            .graph()
            .state::<TouchCalculator>()
            .expect("touch calculator present");
        for event in touch.new_events() {
            self.emitted
                .entry((event.frame, format!("{:?}", event.player)))
                .or_insert(event.player_position);
        }
        Ok(advance)
    }

    fn finish_replay(&mut self, processor: &dyn ProcessorView) -> SubtrActorResult<()> {
        self.analysis.finish_replay(processor)
    }
}

#[test]
fn touch_player_position_stays_at_the_contact_frame() {
    let replay = common::parse_replay("assets/air-dribble-goal-mouth-2026-05-24.replay");
    let clip = clip_replay_around(&replay, 7000, 7300, 60, 60).expect("clip builds");
    let collector = EmittedTouchPositions {
        analysis: AnalysisNodeCollector::new(
            graph_with_builtin_analysis_nodes(["touch"]).expect("touch graph builds"),
        ),
        emitted: HashMap::new(),
    }
    .process_replay(&clip.to_replay())
    .expect("clip processes");
    let touch = collector
        .analysis
        .graph()
        .state::<TouchCalculator>()
        .expect("touch calculator present");

    let long_flights = touch
        .events()
        .iter()
        .filter(|event| {
            event
                .ball_movement
                .as_ref()
                .is_some_and(|movement| movement.end_frame >= movement.start_frame + 10)
        })
        .count();
    assert!(
        long_flights > 0,
        "clip should credit multi-frame ball travel"
    );
    for event in touch.events() {
        let emitted = collector.emitted[&(event.frame, format!("{:?}", event.player))];
        assert_eq!(
            event.player_position, emitted,
            "touch at frame {} moved from its contact position",
            event.frame
        );
    }
}
