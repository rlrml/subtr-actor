use super::*;

#[test]
fn counter_expansion_is_bounded_across_signed_extremes() {
    for (previous, current, expected) in [
        (3, 5, 2),
        (5, 5, 0),
        (5, 0, 0),
        (i32::MAX, i32::MIN, 0),
        (i32::MIN, i32::MAX, MAX_COUNTER_EVENTS_PER_UPDATE),
        (0, i32::MAX, MAX_COUNTER_EVENTS_PER_UPDATE),
        (i32::MAX - 1, i32::MAX, 1),
    ] {
        assert_eq!(bounded_counter_delta(previous, current), expected);
    }
}

#[test]
fn replicated_counter_updates_are_clamped_without_replaying_the_backlog() {
    let bytes = std::fs::read("assets/post-eac-ranked-duel-2026-04-28-a.replay").unwrap();
    let replay = boxcars::ParserBuilder::new(&bytes)
        .must_parse_network_data()
        .parse()
        .unwrap();
    let mut processor = ReplayProcessor::new(&replay).unwrap();
    processor.process_long_enough_to_get_actor_ids().unwrap();
    let player = processor.team_zero[0].clone();
    let player_actor = processor.player_to_actor_id[&player];
    let car_actor = processor.get_car_actor_id(&player).unwrap();
    let shots_key = *processor.get_object_id_for_key(MATCH_SHOTS_KEY).unwrap();
    let dodge_key = processor
        .cached_object_ids
        .dodges_refreshed_counter
        .unwrap();
    processor
        .player_stat_counters
        .insert((player.clone(), PlayerStatEventKind::Shot), i32::MIN);
    processor
        .dodge_refreshed_counters
        .insert((player, car_actor), i32::MIN);
    let mut frame = boxcars::Frame {
        time: 20.0,
        delta: 0.1,
        new_actors: Vec::new(),
        deleted_actors: Vec::new(),
        updated_actors: [(player_actor, shots_key), (car_actor, dodge_key)]
            .map(|(actor_id, object_id)| boxcars::UpdatedAttribute {
                actor_id,
                object_id,
                stream_id: boxcars::StreamId(0),
                attribute: boxcars::Attribute::Int(i32::MAX - 1),
            })
            .to_vec(),
    };
    processor.update_player_stat_events(&frame, 400).unwrap();
    processor
        .update_dodge_refreshed_events(&frame, 400)
        .unwrap();
    assert_eq!(
        processor.current_frame_player_stat_events.len(),
        MAX_COUNTER_EVENTS_PER_UPDATE as usize
    );
    assert_eq!(
        processor.current_frame_dodge_refreshed_events.len(),
        MAX_COUNTER_EVENTS_PER_UPDATE as usize
    );
    assert_eq!(
        processor
            .current_frame_dodge_refreshed_events
            .last()
            .unwrap()
            .counter_value,
        i32::MAX - 1
    );

    for update in &mut frame.updated_actors {
        update.attribute = boxcars::Attribute::Int(i32::MAX);
    }
    processor.update_player_stat_events(&frame, 401).unwrap();
    processor
        .update_dodge_refreshed_events(&frame, 401)
        .unwrap();
    assert_eq!(processor.current_frame_player_stat_events.len(), 1);
    assert_eq!(processor.current_frame_dodge_refreshed_events.len(), 1);
    assert_eq!(
        processor.current_frame_dodge_refreshed_events[0].counter_value,
        i32::MAX
    );
}

#[test]
fn goal_dedup_drops_keyframe_resend_and_accepts_distinct_goal_with_lagged_score() {
    let bytes = std::fs::read("assets/post-eac-ranked-duel-2026-04-28-a.replay").unwrap();
    let replay = boxcars::ParserBuilder::new(&bytes)
        .must_parse_network_data()
        .parse()
        .unwrap();
    let mut processor = ReplayProcessor::new(&replay).unwrap();
    processor.process_long_enough_to_get_actor_ids().unwrap();

    let explosion_key = *processor
        .get_object_id_for_key(BALL_EXPLOSION_DATA_EXTENDED_KEY)
        .unwrap();
    let team_zero_actor = processor.get_team_actor_id_for_side(true).unwrap();
    let team_score_key = *processor
        .get_object_id_for_key(TEAM_GAME_SCORE_KEY)
        .or_else(|_| processor.get_object_id_for_key(TEAM_INFO_SCORE_KEY))
        .unwrap();
    let game_actor = processor.get_metadata_actor_id().unwrap();
    let scored_on_key = *processor
        .get_object_id_for_key(REPLICATED_SCORED_ON_TEAM_KEY)
        .unwrap();
    let ball_actor = processor.ball_actor_id.unwrap_or(boxcars::ActorId(99));

    let make_explosion = |actor: i32, x: f32, secondary: i32| {
        boxcars::Attribute::ExtendedExplosion(boxcars::ExtendedExplosion {
            explosion: boxcars::Explosion {
                flag: true,
                actor: boxcars::ActorId(actor),
                location: boxcars::Vector3f {
                    x,
                    y: 5120.0,
                    z: 200.0,
                },
            },
            unknown1: false,
            secondary_actor: boxcars::ActorId(secondary),
        })
    };

    // Goal 1 at t=20.0 with team 0 score updating to 1.
    let frame1 = boxcars::Frame {
        time: 20.0,
        delta: 0.1,
        new_actors: Vec::new(),
        deleted_actors: Vec::new(),
        updated_actors: vec![
            boxcars::UpdatedAttribute {
                actor_id: game_actor,
                object_id: scored_on_key,
                stream_id: boxcars::StreamId(0),
                attribute: boxcars::Attribute::Byte(1),
            },
            boxcars::UpdatedAttribute {
                actor_id: team_zero_actor,
                object_id: team_score_key,
                stream_id: boxcars::StreamId(0),
                attribute: boxcars::Attribute::Int(1),
            },
            boxcars::UpdatedAttribute {
                actor_id: ball_actor,
                object_id: explosion_key,
                stream_id: boxcars::StreamId(0),
                attribute: make_explosion(10, 100.0, 20),
            },
        ],
    };
    processor.actor_state.process_frame(&frame1, 100).unwrap();
    processor.update_goal_events(&frame1, 100).unwrap();
    assert_eq!(processor.goal_events.len(), 1);
    assert_eq!(processor.goal_events[0].team_zero_score, Some(1));
    assert_eq!(processor.goal_events[0].team_one_score, Some(0));

    // Keyframe re-send of the exact same explosion payload 40s later must be dropped.
    let keyframe_resend = boxcars::Frame {
        time: 60.0,
        delta: 0.1,
        new_actors: Vec::new(),
        deleted_actors: Vec::new(),
        updated_actors: vec![boxcars::UpdatedAttribute {
            actor_id: ball_actor,
            object_id: explosion_key,
            stream_id: boxcars::StreamId(0),
            attribute: make_explosion(10, 100.0, 20),
        }],
    };
    processor
        .actor_state
        .process_frame(&keyframe_resend, 500)
        .unwrap();
    processor.update_goal_events(&keyframe_resend, 500).unwrap();
    assert_eq!(
        processor.goal_events.len(),
        1,
        "keyframe re-send of identical explosion payload must not create a phantom goal"
    );

    // Distinct Goal 2 at t=75.0 whose replicated team score is lagged at (1, 0)
    // must still be recorded and derive (2, 0).
    let lagged_second_goal = boxcars::Frame {
        time: 75.0,
        delta: 0.1,
        new_actors: Vec::new(),
        deleted_actors: Vec::new(),
        updated_actors: vec![
            boxcars::UpdatedAttribute {
                actor_id: game_actor,
                object_id: scored_on_key,
                stream_id: boxcars::StreamId(0),
                attribute: boxcars::Attribute::Byte(1),
            },
            boxcars::UpdatedAttribute {
                actor_id: ball_actor,
                object_id: explosion_key,
                stream_id: boxcars::StreamId(0),
                attribute: make_explosion(11, -150.0, 21),
            },
        ],
    };
    processor
        .actor_state
        .process_frame(&lagged_second_goal, 650)
        .unwrap();
    processor
        .update_goal_events(&lagged_second_goal, 650)
        .unwrap();
    assert_eq!(processor.goal_events.len(), 2);
    assert_eq!(processor.goal_events[1].team_zero_score, Some(2));
    assert_eq!(processor.goal_events[1].team_one_score, Some(0));
}
