mod common;

use subtr_actor::{
    ArenaGeometry, BallFrame, DROPSHOT_TILE_CIRCUMRADIUS, DropshotTileState, ReplayDataCollector,
    ReplayGameMode, ReplayProcessor, StatsTimelineCollector,
};

struct GameModeFixture {
    path: &'static str,
    game_mode: ReplayGameMode,
    game_info_class: Option<&'static str>,
    ball_archetype: Option<&'static str>,
}

const GAME_MODE_FIXTURES: &[GameModeFixture] = &[
    GameModeFixture {
        path: "assets/post-eac-ranked-standard-2026-04-28.replay",
        game_mode: ReplayGameMode::Soccar,
        game_info_class: Some("GameInfo_Soccar"),
        ball_archetype: Some("Ball_Default"),
    },
    GameModeFixture {
        path: "assets/replay-format-2026-06-02-v868-32-net11-worldcup-ball.replay",
        game_mode: ReplayGameMode::Soccar,
        game_info_class: Some("GameInfo_Soccar"),
        ball_archetype: Some("Ball_WorldCup"),
    },
    GameModeFixture {
        path: "assets/arena-hoops-dunk-house.replay",
        game_mode: ReplayGameMode::Hoops,
        game_info_class: Some("GameInfo_Basketball"),
        ball_archetype: Some("Ball_BasketBall_Mutator"),
    },
    GameModeFixture {
        path: "assets/replay-format-2017-03-16-v868-17-net-none-online.replay",
        game_mode: ReplayGameMode::Dropshot,
        game_info_class: Some("GameInfo_Breakout"),
        ball_archetype: Some("Ball_Breakout"),
    },
    GameModeFixture {
        path: "assets/replay-format-2026-06-19-v868-32-net11-dropshot-breakout.replay",
        game_mode: ReplayGameMode::Dropshot,
        game_info_class: Some("GameInfo_Breakout"),
        ball_archetype: Some("Ball_Breakout"),
    },
    GameModeFixture {
        path: "assets/game-mode-snow-day.replay",
        game_mode: ReplayGameMode::SnowDay,
        game_info_class: Some("Gameinfo_Hockey"),
        ball_archetype: Some("Ball_Puck"),
    },
    GameModeFixture {
        path: "assets/game-mode-knockout.replay",
        game_mode: ReplayGameMode::Knockout,
        game_info_class: Some("GameInfo_KnockOut"),
        ball_archetype: None,
    },
];

#[test]
fn replay_meta_names_the_rule_set_being_played() {
    for fixture in GAME_MODE_FIXTURES {
        let replay = common::parse_replay(fixture.path);
        let mut processor = ReplayProcessor::new(&replay)
            .unwrap_or_else(|error| panic!("{}: {error:?}", fixture.path));
        let meta = processor
            .process_and_get_replay_meta()
            .unwrap_or_else(|error| panic!("{}: {error:?}", fixture.path));
        let details = &meta.game_type;

        assert_eq!(details.game_mode, fixture.game_mode, "{}", fixture.path);
        assert_eq!(
            details.game_info_class.as_deref(),
            fixture.game_info_class,
            "{}",
            fixture.path
        );
        assert_eq!(
            details.ball_archetype.as_deref(),
            fixture.ball_archetype,
            "{}",
            fixture.path
        );
    }
}

#[test]
fn replay_data_describes_the_arena_and_boost_pads_of_each_mode() {
    let arena_and_pad_count = |path: &str| {
        let replay = common::parse_replay(path);
        let replay_data = ReplayDataCollector::new()
            .get_replay_data(&replay)
            .unwrap_or_else(|error| panic!("{path}: replay data should build: {error:?}"));
        (replay_data.arena, replay_data.boost_pads.len())
    };

    assert_eq!(
        arena_and_pad_count("assets/post-eac-ranked-standard-2026-04-28.replay"),
        (Some(ArenaGeometry::STANDARD_SOCCAR), 34),
    );
    assert_eq!(
        arena_and_pad_count("assets/arena-hoops-dunk-house.replay"),
        (Some(ArenaGeometry::HOOPS), 20),
    );
    assert_eq!(
        arena_and_pad_count(
            "assets/replay-format-2026-06-19-v868-32-net11-dropshot-breakout.replay"
        ),
        (Some(ArenaGeometry::DROPSHOT), 0),
    );
    assert_eq!(
        arena_and_pad_count("assets/game-mode-knockout.replay"),
        (None, 0),
    );
}

#[test]
fn dropshot_floor_follows_the_damage_the_replay_reports() {
    let replay_data = |path: &str| {
        ReplayDataCollector::new()
            .get_replay_data(&common::parse_replay(path))
            .unwrap_or_else(|error| panic!("{path}: replay data should build: {error:?}"))
    };
    assert_eq!(
        replay_data("assets/arena-hoops-dunk-house.replay").dropshot_floor,
        None
    );

    let data =
        replay_data("assets/replay-format-2026-06-19-v868-32-net11-dropshot-breakout.replay");
    let floor = data.dropshot_floor.expect("dropshot floor");
    assert_eq!(floor.tiles.len(), 140);

    // The first hit is an uncharged ball landing on a single tile.
    let first = &floor.tile_events[0];
    assert_eq!(first.state, DropshotTileState::Damaged);
    let tile = &floor.tiles[first.tile];
    let BallFrame::Data { rigid_body } = &data.frame_data.ball_data.frames()[first.frame] else {
        panic!("ball should be in play when a tile is damaged");
    };
    let ball_distance = (rigid_body.location.x - tile.x).hypot(rigid_body.location.y - tile.y);
    assert!(
        ball_distance < DROPSHOT_TILE_CIRCUMRADIUS,
        "{ball_distance}"
    );

    let mut states = vec![DropshotTileState::Intact; floor.tiles.len()];
    let mut destroyed = 0;
    for event in &floor.tile_events {
        let allowed = match event.state {
            DropshotTileState::Intact => states[event.tile] != DropshotTileState::Intact,
            DropshotTileState::Damaged => states[event.tile] == DropshotTileState::Intact,
            DropshotTileState::Destroyed => states[event.tile] == DropshotTileState::Damaged,
        };
        assert!(allowed, "{event:?} from {:?}", states[event.tile]);
        states[event.tile] = event.state;
        destroyed += usize::from(event.state == DropshotTileState::Destroyed);
    }
    assert!(destroyed > 0);
}

#[test]
fn knockout_cars_are_linked_to_their_players() {
    let replay = common::parse_replay("assets/game-mode-knockout.replay");
    let timeline = StatsTimelineCollector::new()
        .get_legacy_replay_stats_timeline(&replay)
        .expect("knockout timeline");

    assert_eq!(timeline.replay_meta.player_count(), 8);
    let moving_players = timeline
        .frames
        .last()
        .expect("timeline frames")
        .players
        .iter()
        .filter(|player| player.movement.tracked_time > 0.0)
        .count();
    assert_eq!(moving_players, 8);
}

#[test]
fn replay_without_network_frames_still_yields_a_timeline() {
    let replay = common::parse_replay("assets/no-network-frames.replay");
    let timeline = StatsTimelineCollector::new()
        .get_legacy_replay_stats_timeline(&replay)
        .expect("frameless timeline");

    assert_eq!(timeline.replay_meta.player_count(), 0);
    assert!(timeline.events.events.is_empty());
}
