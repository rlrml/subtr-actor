use super::*;

#[test]
fn round_reset_discards_only_default_remote_poses() {
    let empty = rigid_body(SaRigidBody::default());
    let mut frame = LiveFrame {
        ball: Some(empty),
        players: (0..3)
            .map(|player_index| LivePlayerFrame {
                player_index,
                rigid_body: Some(empty),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    frame.players[2].rigid_body.as_mut().unwrap().location.z = 17.0;
    discard_uninitialized_replicas(&mut frame, 1);
    assert!(frame.ball.is_none());
    assert!(frame.players[0].rigid_body.is_none());
    assert_eq!(frame.players[1].rigid_body, Some(empty));
    assert_eq!(frame.players[2].rigid_body.unwrap().location.z, 17.0);
}

#[test]
fn joining_mid_match_baselines_scores_and_attributes_only_observed_changes() {
    let mut frame = LiveFrame {
        team_zero_score: Some(3),
        team_one_score: Some(1),
        players: vec![LivePlayerFrame {
            player_index: 7,
            is_team_0: true,
            match_stats: Some(LiveMatchStats {
                goals: 2,
                shots: 4,
                ..Default::default()
            }),
            dodge_active: 1,
            boost_amount: -1.0,
            ..Default::default()
        }],
        ..Default::default()
    };
    let previous = ClientSample::default().derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    assert_eq!(frame.events, LiveExplicitEvents::default());
    assert_eq!(frame.players[0].dodge_active, 0);
    assert_eq!(frame.players[0].boost_amount, -1.0);
    frame.team_zero_score = Some(4);
    frame.players[0].match_stats.as_mut().unwrap().goals += 1;
    frame.players[0].match_stats.as_mut().unwrap().shots += 1;
    previous.derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    assert_eq!(frame.events.goals[0].player, Some(player_id(7)));
    assert_eq!(
        frame.events.player_stat_events[0].kind,
        LivePlayerStatEventKind::Shot
    );
}

#[test]
fn boost_gain_requires_a_continuous_car_near_a_pad() {
    let mut frame = LiveFrame {
        dt: 0.01,
        players: vec![LivePlayerFrame {
            rigid_body: Some(rigid_body(SaRigidBody {
                location: SaVec3 {
                    x: 0.0,
                    y: -4240.0,
                    z: 20.0,
                },
                ..Default::default()
            })),
            ..Default::default()
        }],
        ..Default::default()
    };
    let previous = ClientSample::default().derive(&mut frame, Some(0));
    frame.players[0].boost_amount = 30.0;
    previous.derive(&mut frame, Some(0));
    assert_eq!(frame.events.boost_pad_events[0].pad_id, "1");
    frame.events = Default::default();
    frame.players[0].rigid_body.as_mut().unwrap().location.y = 4240.0;
    previous.derive(&mut frame, Some(0));
    assert!(frame.events.boost_pad_events.is_empty());
}

#[test]
fn replacements_and_gaps_start_new_scoreboard_baselines() {
    let mut frame = LiveFrame {
        team_zero_score: Some(1),
        team_one_score: Some(0),
        players: vec![LivePlayerFrame {
            player_index: 3,
            is_team_0: true,
            match_stats: Some(LiveMatchStats::default()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let prior = ClientSample::default().derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    frame.players[0].player_index = 9;
    let stats = frame.players[0].match_stats.as_mut().unwrap();
    stats.shots = 5;
    stats.goals = 2;
    frame.team_zero_score = Some(2);
    let replacement = prior.derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    assert_eq!(frame.events.goals.len(), 1);
    assert!(frame.events.goals[0].player.is_none());
    assert!(frame.events.player_stat_events.is_empty());

    frame.events = Default::default();
    frame.team_zero_score = None;
    frame.players.clear();
    let gap = replacement.derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    frame.team_zero_score = Some(4);
    gap.derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    assert_eq!(frame.events, LiveExplicitEvents::default());
}

fn moving_car(index: u32, team: bool, x: f32, vx: f32) -> LivePlayerFrame {
    LivePlayerFrame {
        player_index: index,
        is_team_0: team,
        match_stats: Some(LiveMatchStats::default()),
        boost_amount: -1.0,
        rigid_body: Some(rigid_body(SaRigidBody {
            location: SaVec3 {
                x,
                y: -4240.0,
                z: 20.0,
            },
            rotation: SaQuat {
                w: 1.0,
                ..Default::default()
            },
            has_linear_velocity: 1,
            linear_velocity: SaVec3 {
                x: vx,
                ..Default::default()
            },
            ..Default::default()
        })),
        ..Default::default()
    }
}

#[test]
fn estimate_an_unobserved_pad_only_on_entry_and_yield_to_replicated_edges() {
    let mut frame = LiveFrame {
        dt: 0.01,
        ball: moving_car(0, true, 0.0, 0.0).rigid_body,
        ball_has_been_hit: Some(true),
        players: vec![moving_car(3, true, -180.0, 2000.0)],
        ..Default::default()
    };
    let prior = ClientSample::default().derive(&mut frame, Some(0));
    frame.time = 4.1;
    frame.players[0].rigid_body.as_mut().unwrap().location.x = -160.0;
    let after = prior.derive(&mut frame, Some(0));
    assert_eq!(frame.events.boost_pad_events.len(), 1);
    let mut edge = frame.events.boost_pad_events.pop().unwrap();
    assert_eq!(edge.player, Some(player_id(3)));
    edge.player = None;
    frame.events.boost_pad_events.push(edge.clone());
    frame.time += 0.01;
    after.derive(&mut frame, Some(0));
    assert!(frame.events.boost_pad_events.is_empty());
    frame.players[0].boost_amount = 128.0;
    frame.events.boost_pad_events.push(edge);
    let mut before_gain = moving_car(3, true, -180.0, 2000.0);
    before_gain.boost_amount = 100.0;
    let mut first = LiveFrame {
        players: vec![before_gain],
        ..Default::default()
    };
    ClientSample::default()
        .derive(&mut first, Some(0))
        .derive(&mut frame, Some(0));
    assert_eq!(frame.events.boost_pad_events.len(), 1);
    assert_eq!(frame.events.boost_pad_events[0].player, Some(player_id(3)));
}

#[test]
fn demolition_requires_a_retained_victim_and_yields_to_ticker_confirmation() {
    let mut frame = LiveFrame {
        ball: moving_car(0, true, 0.0, 0.0).rigid_body,
        time: 7.0,
        dt: 0.01,
        ball_has_been_hit: Some(true),
        players: vec![
            moving_car(3, true, 0.0, 2200.0),
            moving_car(4, false, 145.0, 0.0),
        ],
        ..Default::default()
    };
    let before = ClientSample::default().derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    frame.time += 0.01;
    let mut departing = frame.clone();
    departing.players.pop();
    let departed = before.derive(&mut departing, Some(SA_NO_PLAYER_INDEX));
    assert!(departed.pending_demos.is_empty());
    frame.players[1].rigid_body = None;
    let pending = before.derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    assert!(frame.events.demolishes.is_empty());
    frame.time += 0.21;
    let mut no_ticker = frame.clone();
    pending.derive(&mut no_ticker, Some(SA_NO_PLAYER_INDEX));
    let demo = &no_ticker.events.demolishes[0];
    assert_eq!(
        (&demo.attacker, &demo.victim),
        (&player_id(3), &player_id(4))
    );
    assert_eq!(demo.timing.frame_and_time.unwrap().1, 7.01);
    let mut ticker = demo.clone();
    ticker.attacker = player_id(5);
    frame.events.demolishes.push(ticker);
    let confirmed = pending.derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    assert_eq!(frame.events.demolishes.len(), 1);
    assert_eq!(frame.events.demolishes[0].attacker, player_id(5));
    frame.time += 0.02;
    confirmed.derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    assert!(frame.events.demolishes.is_empty());
}

#[test]
fn a_team_change_needs_a_ball_impulse_and_a_car_in_contact() {
    let car = moving_car(7, true, 0.0, 0.0);
    let mut ball = car.rigid_body.unwrap();
    ball.location.x = 135.0;
    let mut frame = LiveFrame {
        dt: 0.01,
        ball_has_been_hit: Some(true),
        possession_team_is_team_0: Some(false),
        ball: Some(ball),
        players: vec![car],
        ..Default::default()
    };
    let last = ClientSample::default().derive(&mut frame, Some(SA_NO_PLAYER_INDEX));
    frame.possession_team_is_team_0 = Some(true);
    assert!(last.contest_touch(&frame).is_none());
    ball.linear_velocity.as_mut().unwrap().x = 600.0;
    frame.ball = Some(ball);
    assert_eq!(
        last.contest_touch(&frame).unwrap().player,
        Some(player_id(7))
    );
    frame.players[0].rigid_body.as_mut().unwrap().location.x = -500.0;
    assert!(last.contest_touch(&frame).is_none());
}

#[test]
fn remote_position_advances_from_the_last_packet_until_the_next_update() {
    let mut raw = LiveFrame {
        players: vec![
            moving_car(0, true, 100.0, 1000.0),
            moving_car(1, false, 300.0, 2000.0),
            moving_car(2, false, 400.0, 500.0),
        ],
        ..Default::default()
    };
    raw.players[2].rigid_body.as_mut().unwrap().sleeping = true;
    let mut previous = ClientSample::default();
    let mut sample = |raw: &LiveFrame| {
        let mut frame = raw.clone();
        previous = previous.derive(&mut frame, None);
        previous.advance_remote_cars(&mut frame, 0);
        frame
            .players
            .iter()
            .filter_map(|p| p.rigid_body.map(|b| b.location.x))
            .collect::<Vec<_>>()
    };

    assert_eq!(sample(&raw), [100.0, 300.0, 400.0]);
    raw.time = 0.025;
    assert_eq!(sample(&raw), [100.0, 350.0, 400.0]);
    raw.time = 0.05;
    assert_eq!(sample(&raw), [100.0, 400.0, 400.0]);
    raw.time = 0.25;
    assert_eq!(sample(&raw), [100.0, 500.0, 400.0]);

    let remote = raw.players[1].rigid_body.as_mut().unwrap();
    remote.location.x = 440.0;
    remote.linear_velocity.as_mut().unwrap().x = -500.0;
    raw.time = 0.26;
    assert_eq!(sample(&raw), [100.0, 440.0, 400.0]);
    let packet = raw.players[1].rigid_body.take();
    raw.time = 0.27;
    assert_eq!(sample(&raw), [100.0, 400.0]);
    raw.players[1].rigid_body = packet;
    raw.time = 0.28;
    assert_eq!(sample(&raw), [100.0, 440.0, 400.0]);
}
