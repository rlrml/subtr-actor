//! Clip-based regression tests pinning real-match Musty and Breezi flicks.

mod common;

use subtr_actor::{EventPayload, FlickEvent, StatsTimelineEventCollector, clip_replay_around};

#[test]
fn clip_detects_real_match_musty_and_breezi_flicks() {
    let cases = [
        // Ground Musty flick (WarBean)
        (
            "assets/ranked-standard-state-name-index-collision-2024-08-25.replay",
            5670usize,
            5745usize,
            212.32f32,
            "musty",
        ),
        // Ground Breezi flick (Alfa 155 Q4 DTM)
        (
            "assets/recent-ranked-standard-2026-03-10-a.replay",
            5005usize,
            5080usize,
            179.09f32,
            "breezi",
        ),
        // Ground Breezi flick (mrtyzz.)
        (
            "assets/replay-format-2026-03-03-v868-32-net11-dodge-refresh-counter.replay",
            4985usize,
            5060usize,
            193.74f32,
            "breezi",
        ),
        // Air-dribble Musty flick (mrtyzz.)
        (
            "assets/replay-format-2026-03-03-v868-32-net11-dodge-refresh-counter.replay",
            8210usize,
            8290usize,
            305.35f32,
            "musty",
        ),
        // Flip-reset Musty flick (rayman ty)
        (
            "assets/replay-format-2026-03-03-v868-32-net11-dodge-refresh-counter.replay",
            2100usize,
            2185usize,
            94.34f32,
            "musty",
        ),
    ];

    for (replay_path, start_frame, end_frame, expected_dodge_time, expected_kind) in cases {
        let replay = common::parse_replay(replay_path);
        let clip = clip_replay_around(&replay, start_frame, end_frame, 120, 120)
            .expect("clip should build");
        let timeline = StatsTimelineEventCollector::new()
            .get_replay_stats_timeline_scaffold(&clip.to_replay())
            .expect("stats timeline should build from musty/breezi clip");
        let flicks: Vec<&FlickEvent> =
            common::event_payloads_by_stream(&timeline, "flick", |payload| match payload {
                EventPayload::Flick(event) => Some(event),
                _ => None,
            });
        let flick = flicks
            .iter()
            .copied()
            .find(|event| (event.dodge_time - expected_dodge_time).abs() < 0.15)
            .unwrap_or_else(|| {
                panic!(
                    "expected {expected_kind} flick near {expected_dodge_time:.2}s in \
                     {replay_path}; got {flicks:#?}"
                )
            });
        assert_eq!(
            flick.kind, expected_kind,
            "expected {expected_kind} flick near {expected_dodge_time:.2}s in {replay_path}; \
             got {flick:#?}"
        );
    }
}
