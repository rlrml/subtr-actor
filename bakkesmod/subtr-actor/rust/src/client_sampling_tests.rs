use super::*;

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
            ..Default::default()
        }],
        ..Default::default()
    };
    let previous = ClientSample::default().derive(&mut frame, SA_NO_PLAYER_INDEX);
    assert_eq!(frame.events, LiveExplicitEvents::default());
    assert_eq!(frame.players[0].dodge_active, 0);
    assert_eq!(frame.players[0].boost_amount, -1.0);
    frame.team_zero_score = Some(4);
    frame.players[0].match_stats.as_mut().unwrap().goals += 1;
    frame.players[0].match_stats.as_mut().unwrap().shots += 1;
    previous.derive(&mut frame, SA_NO_PLAYER_INDEX);
    assert_eq!(frame.events.goals[0].player, Some(player_id(7)));
    assert_eq!(
        frame.events.player_stat_events[0].kind,
        LivePlayerStatEventKind::Shot
    );
}

#[test]
fn boost_requires_a_continuous_local_car_near_a_pad() {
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
    let previous = ClientSample::default().derive(&mut frame, 0);
    frame.players[0].boost_amount = 30.0;
    previous.derive(&mut frame, 0);
    assert_eq!(frame.events.boost_pad_events[0].pad_id, "1");
    frame.events = Default::default();
    frame.players[0].rigid_body.as_mut().unwrap().location.y = 4240.0;
    previous.derive(&mut frame, 0);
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
    let prior = ClientSample::default().derive(&mut frame, SA_NO_PLAYER_INDEX);
    frame.players[0].player_index = 9;
    let stats = frame.players[0].match_stats.as_mut().unwrap();
    stats.shots = 5;
    stats.goals = 2;
    frame.team_zero_score = Some(2);
    let replacement = prior.derive(&mut frame, SA_NO_PLAYER_INDEX);
    assert_eq!(frame.events.goals.len(), 1);
    assert!(frame.events.goals[0].player.is_none());
    assert!(frame.events.player_stat_events.is_empty());

    frame.events = Default::default();
    frame.team_zero_score = None;
    frame.players.clear();
    let gap = replacement.derive(&mut frame, SA_NO_PLAYER_INDEX);
    frame.team_zero_score = Some(4);
    gap.derive(&mut frame, SA_NO_PLAYER_INDEX);
    assert_eq!(frame.events, LiveExplicitEvents::default());
}
