/// The live drain over a transaction log, with queues a consumer drains (or
/// leaves undrained) independently.
#[derive(Default)]
struct DrainHarness {
    log: TimelineTransactionLog,
    index: DrainIndex,
    events: Vec<SaMechanicEvent>,
    annotations: Vec<SaReplayAnnotation>,
    emitted_ids: HashSet<String>,
    team_events: Vec<SaTeamEvent>,
    emitted_team_event_ids: HashSet<String>,
    goal_context_events: Vec<SaGoalContextEvent>,
    emitted_goal_context_ids: HashSet<String>,
}

impl DrainHarness {
    fn project(&mut self, projection: &[Event]) {
        self.log.apply_projection(projection).unwrap();
        self.index.push_new_events(
            &self.log,
            DrainQueues {
                mechanics: MechanicSink {
                    events: &mut self.events,
                    annotations: &mut self.annotations,
                    emitted_ids: &mut self.emitted_ids,
                    player_indices: None,
                },
                team_events: &mut self.team_events,
                emitted_team_event_ids: &mut self.emitted_team_event_ids,
                goal_context_events: &mut self.goal_context_events,
                emitted_goal_context_ids: &mut self.emitted_goal_context_ids,
            },
        );
    }

    fn drain_annotations(&mut self) -> Vec<SaReplayAnnotation> {
        std::mem::take(&mut self.annotations)
    }
}

fn full_view_annotations(events: Vec<Event>) -> Vec<SaReplayAnnotation> {
    let mut annotations = Vec::new();
    push_drainable_events_from_timeline(
        DrainQueues {
            mechanics: MechanicSink {
                events: &mut Vec::new(),
                annotations: &mut annotations,
                emitted_ids: &mut HashSet::new(),
                player_indices: None,
            },
            team_events: &mut Vec::new(),
            emitted_team_event_ids: &mut HashSet::new(),
            goal_context_events: &mut Vec::new(),
            emitted_goal_context_ids: &mut HashSet::new(),
        },
        &ReplayStatsTimelineEvents { events },
    );
    annotations
}

fn annotations_of(
    annotations: &[SaReplayAnnotation],
    kind: SaMechanicKind,
) -> Vec<SaReplayAnnotation> {
    annotations
        .iter()
        .filter(|annotation| annotation.kind == kind)
        .copied()
        .collect()
}

const RESET_FRAME: usize = 100;
const RESET_TIME: f32 = 10.0;

/// The on-ball dodge reset, before its outcome is known or after it was used
/// at `used_at`.
fn flip_reset_acquisition(used_at: Option<f32>) -> Event {
    let mut event = event_envelope(
        "dodge_reset:100:0",
        "dodge_reset",
        RESET_FRAME,
        RESET_TIME,
        Some(RemoteId::SplitScreen(0)),
        Some(true),
        EventPayload::DodgeReset(DodgeResetEvent {
            time: RESET_TIME,
            frame: RESET_FRAME,
            player: RemoteId::SplitScreen(0),
            player_position: None,
            is_team_0: true,
            counter_value: 1,
            on_ball: true,
            used: used_at.is_some(),
            outcome: used_at.map(|_| subtr_actor::FlipResetOutcome::Used),
            time_to_use: used_at.map(|time| time - RESET_TIME),
        }),
    );
    if used_at.is_none() {
        event.meta.lifecycle = EventLifecycle::Confirmed;
    }
    event
}

/// The `flip_reset` span from the reset to the touch that used it.
fn flip_reset_use(use_frame: usize, use_time: f32) -> Event {
    let mut event = event_envelope(
        "flip_reset:100:0",
        "flip_reset",
        RESET_FRAME,
        RESET_TIME,
        Some(RemoteId::SplitScreen(0)),
        Some(true),
        EventPayload::FlipReset(subtr_actor::FlipResetEvent {
            time: use_time,
            frame: use_frame,
            reset_time: RESET_TIME,
            reset_frame: RESET_FRAME,
            player: RemoteId::SplitScreen(0),
            player_position: None,
            is_team_0: true,
            counter_value: 1,
            time_since_reset: use_time - RESET_TIME,
        }),
    );
    event.meta.timing = EventTiming::Span {
        start_frame: RESET_FRAME,
        end_frame: use_frame,
        start_time: RESET_TIME,
        end_time: use_time,
    };
    event
}

fn assert_one_used_flip_reset(
    annotations: &[SaReplayAnnotation],
    use_frame: u64,
    use_time: f32,
) {
    let resets = annotations_of(annotations, SaMechanicKind::FlipReset);
    assert_eq!(resets.len(), 1, "one reset is acquired: {annotations:?}");
    assert_eq!(resets[0].start_frame, RESET_FRAME as u64);
    assert_eq!(resets[0].start_time, RESET_TIME);
    let uses = annotations_of(annotations, SaMechanicKind::FlipResetUsed);
    assert_eq!(uses.len(), 1, "one use is credited: {annotations:?}");
    assert_eq!(uses[0].player_index, resets[0].player_index);
    assert_eq!(uses[0].start_frame, RESET_FRAME as u64);
    assert_eq!(uses[0].end_frame, use_frame);
    assert_eq!(uses[0].end_time, use_time);
}

#[test]
fn flip_reset_used_in_a_later_projection_counts_once() {
    let mut drain = DrainHarness::default();
    drain.project(&[flip_reset_acquisition(None)]);
    let mut annotations = drain.drain_annotations();
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].kind, SaMechanicKind::FlipReset);
    assert_eq!(annotations[0].end_time, RESET_TIME);

    drain.project(&[flip_reset_acquisition(Some(11.0)), flip_reset_use(110, 11.0)]);
    let later = drain.drain_annotations();
    assert_eq!(
        annotations_of(&later, SaMechanicKind::FlipReset).len(),
        0,
        "the use must not announce a second reset: {later:?}"
    );
    annotations.extend(later);
    assert_one_used_flip_reset(&annotations, 110, 11.0);
}

#[test]
fn flip_reset_acquired_and_used_in_one_projection_spans_to_the_use() {
    let mut drain = DrainHarness::default();
    drain.project(&[flip_reset_acquisition(Some(11.0)), flip_reset_use(110, 11.0)]);
    let annotations = drain.drain_annotations();
    assert_one_used_flip_reset(&annotations, 110, 11.0);
    let reset = annotations_of(&annotations, SaMechanicKind::FlipReset)[0];
    assert_eq!((reset.end_frame, reset.end_time), (110, 11.0));
}

#[test]
fn unused_flip_reset_stays_one_unconverted_reset() {
    let mut drain = DrainHarness::default();
    drain.project(&[flip_reset_acquisition(None)]);
    let annotations = drain.drain_annotations();
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].kind, SaMechanicKind::FlipReset);
    assert_eq!(annotations[0].end_time, annotations[0].start_time);
}

#[test]
fn replay_flip_reset_credits_its_use_at_the_use_even_when_short() {
    let use_time = RESET_TIME + 0.02;
    let annotations = full_view_annotations(vec![
        flip_reset_acquisition(Some(use_time)),
        flip_reset_use(101, use_time),
    ]);
    assert_one_used_flip_reset(&annotations, 101, use_time);
    let reset = annotations_of(&annotations, SaMechanicKind::FlipReset)[0];
    assert_eq!(reset.end_time, use_time);
}

fn retrospective_span_events() -> (Event, Event) {
    let moment = normalized_mechanic("speed_flip:10:0", "speed_flip", 1000, 10.0);
    let mut span = normalized_mechanic("half_flip:800:0", "half_flip", 800, 8.0);
    span.meta.timing = EventTiming::Span {
        start_frame: 800,
        end_frame: 900,
        start_time: 8.0,
        end_time: 9.0,
    };
    (moment, span)
}

#[test]
fn retrospective_span_is_annotated_behind_an_undrained_event() {
    let (moment, span) = retrospective_span_events();
    let mut drain = DrainHarness::default();
    drain.project(std::slice::from_ref(&moment));
    assert_eq!(drain.drain_annotations().len(), 1);
    // The event queue keeps the moment undrained; the span sorts ahead of it.
    drain.project(&[moment, span]);

    let annotations = drain.drain_annotations();
    assert_eq!(annotations.len(), 1, "{annotations:?}");
    assert_eq!(annotations[0].kind, SaMechanicKind::HalfFlip);
    assert_eq!((annotations[0].start_time, annotations[0].end_time), (8.0, 9.0));
    let kinds: Vec<_> = drain.events.iter().map(|event| event.kind).collect();
    assert_eq!(kinds, [SaMechanicKind::HalfFlip, SaMechanicKind::SpeedFlip]);
}

#[test]
fn retrospective_span_is_annotated_behind_an_undrained_annotation() {
    let (moment, span) = retrospective_span_events();
    let mut drain = DrainHarness::default();
    drain.project(std::slice::from_ref(&moment));
    drain.events.clear();
    drain.project(&[moment, span]);

    let kinds: Vec<_> = drain.drain_annotations().iter().map(|a| a.kind).collect();
    assert_eq!(kinds, [SaMechanicKind::SpeedFlip, SaMechanicKind::HalfFlip]);
    assert_eq!(drain.events.len(), 1);
    assert_eq!(drain.events[0].kind, SaMechanicKind::HalfFlip);
}

#[test]
fn demolition_credits_attacker_and_victim_once_each() {
    let demolition = demolition_event_envelope(demolition_event(13, 1.3));
    let mut drain = DrainHarness::default();
    drain.project(std::slice::from_ref(&demolition));
    drain.project(std::slice::from_ref(&demolition));
    let live = drain.drain_annotations();
    let replay = full_view_annotations(vec![demolition]);

    for annotations in [live, replay] {
        let demos = annotations_of(&annotations, SaMechanicKind::Demo);
        let deaths = annotations_of(&annotations, SaMechanicKind::Death);
        assert_eq!((demos.len(), deaths.len()), (1, 1), "{annotations:?}");
        assert_eq!((demos[0].player_index, demos[0].is_team_0), (0, 1));
        assert_eq!((deaths[0].player_index, deaths[0].is_team_0), (1, 0));
        assert_eq!(deaths[0].start_time, 1.3);
    }
}

#[test]
fn goal_without_a_scorer_is_credited_to_its_team() {
    let goal = timeline_event_envelope(TimelineEvent {
        time: 5.0,
        frame: Some(50),
        kind: TimelineEventKind::Goal,
        player_id: None,
        player_position: None,
        is_team_0: Some(false),
    });
    let shot = timeline_event_envelope(TimelineEvent {
        time: 4.0,
        frame: Some(40),
        kind: TimelineEventKind::Shot,
        player_id: None,
        player_position: None,
        is_team_0: Some(false),
    });
    let annotations = full_view_annotations(vec![shot, goal]);
    assert_eq!(annotations.len(), 1, "{annotations:?}");
    assert_eq!(annotations[0].kind, SaMechanicKind::Goal);
    assert_eq!(annotations[0].player_index, SA_NO_PLAYER_INDEX);
    assert_eq!(annotations[0].is_team_0, 0);
}

#[test]
fn replay_annotations_number_players_by_roster() {
    let meta = live_replay_meta(&[
        player_at_index(4, true, SaVec3::default()),
        player_at_index(7, false, SaVec3::default()),
    ]);
    let mut demolition = demolition_event(13, 1.3);
    demolition.attacker = RemoteId::SplitScreen(7);
    demolition.victim = RemoteId::SplitScreen(4);
    demolition.attacker_is_team_0 = Some(false);
    demolition.victim_is_team_0 = Some(true);
    let annotations = replay_annotations_from_timeline(
        &meta,
        &ReplayStatsTimelineEvents {
            events: vec![demolition_event_envelope(demolition)],
        },
    );
    let demo = annotations_of(&annotations, SaMechanicKind::Demo)[0];
    let death = annotations_of(&annotations, SaMechanicKind::Death)[0];
    assert_eq!((demo.player_index, death.player_index), (1, 0));
}
