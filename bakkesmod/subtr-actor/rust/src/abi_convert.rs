use super::*;

pub(crate) fn vec3(value: SaVec3) -> Vector3f {
    Vector3f {
        x: value.x,
        y: value.y,
        z: value.z,
    }
}

pub(crate) fn quat(value: SaQuat) -> Quaternion {
    Quaternion {
        x: value.x,
        y: value.y,
        z: value.z,
        w: value.w,
    }
}

const UNREAL_ROTATOR_TO_RADIANS: f32 = std::f32::consts::PI / 32768.0;
/// Replays store angular velocity in hundredths of rad/s; the game reports rad/s.
const REPLAY_ANGULAR_VELOCITY_UNITS_PER_RAD_PER_SECOND: f32 = 100.0;

/// Converts a game actor's state into the rigid-body convention replays use, so
/// live samples reach the detectors exactly like replay frames.
///
/// The rotation is Unreal's `FRotator::Quaternion`: positive pitch raises the
/// nose and positive roll lowers the right side, which in this right-handed
/// quaternion math over Unreal's axes are negative turns about Y and X. Angular
/// velocity is already a world-space vector in the same convention.
pub(crate) fn rigid_body_from_unreal(
    location: SaVec3,
    pitch: i32,
    yaw: i32,
    roll: i32,
    linear_velocity: SaVec3,
    angular_velocity: SaVec3,
) -> SaRigidBody {
    let rotation = glam::Quat::from_euler(
        glam::EulerRot::ZYX,
        yaw as f32 * UNREAL_ROTATOR_TO_RADIANS,
        -(pitch as f32) * UNREAL_ROTATOR_TO_RADIANS,
        -(roll as f32) * UNREAL_ROTATOR_TO_RADIANS,
    );
    let scale = REPLAY_ANGULAR_VELOCITY_UNITS_PER_RAD_PER_SECOND;
    SaRigidBody {
        location,
        rotation: SaQuat {
            x: rotation.x,
            y: rotation.y,
            z: rotation.z,
            w: rotation.w,
        },
        linear_velocity,
        angular_velocity: SaVec3 {
            x: angular_velocity.x * scale,
            y: angular_velocity.y * scale,
            z: angular_velocity.z * scale,
        },
        has_linear_velocity: 1,
        has_angular_velocity: 1,
        sleeping: 0,
    }
}

pub(crate) fn rigid_body(value: SaRigidBody) -> RigidBody {
    RigidBody {
        location: vec3(value.location),
        rotation: quat(value.rotation),
        sleeping: value.sleeping != 0,
        linear_velocity: (value.has_linear_velocity != 0).then_some(vec3(value.linear_velocity)),
        angular_velocity: (value.has_angular_velocity != 0).then_some(vec3(value.angular_velocity)),
    }
}

pub(crate) fn player_name(player: &SaPlayerFrame) -> Option<String> {
    if player.player_name.is_null() {
        return None;
    }
    let name = unsafe { CStr::from_ptr(player.player_name) }
        .to_string_lossy()
        .trim()
        .to_owned();
    (!name.is_empty()).then_some(name)
}

pub(crate) fn player_car_body_id(player: &SaPlayerFrame) -> Option<u32> {
    if player.has_car_body_id == 0 {
        return None;
    }
    u32::try_from(player.car_body_id).ok()
}

fn live_event_timing(timing: SaEventTiming) -> LiveEventTiming {
    LiveEventTiming {
        frame_and_time: (timing.has_timing != 0).then_some((timing.frame_number, timing.time)),
        seconds_remaining: (timing.has_seconds_remaining != 0).then_some(timing.seconds_remaining),
    }
}

pub(crate) fn live_player_frame(player: &SaPlayerFrame) -> LivePlayerFrame {
    LivePlayerFrame {
        player_index: player.player_index,
        name: player_name(player),
        // The BakkesMod ABI does not replicate platform ids, so identity stays
        // RemoteId::SplitScreen(player_index).
        remote_id: None,
        is_team_0: player.is_team_0 != 0,
        rigid_body: (player.has_rigid_body != 0).then(|| rigid_body(player.rigid_body)),
        boost_amount: player.boost_amount,
        last_boost_amount: player.last_boost_amount,
        boost_active: player.boost_active,
        jump_active: player.jump_active,
        double_jump_active: player.double_jump_active,
        dodge_active: player.dodge_active,
        powerslide_active: player.powerslide_active != 0,
        input: None,
        camera: None,
        dodge_impulse: None,
        dodge_torque: None,
        car_body_id: player_car_body_id(player),
        match_stats: (player.has_match_stats != 0).then_some(LiveMatchStats {
            goals: player.match_goals,
            assists: player.match_assists,
            saves: player.match_saves,
            shots: player.match_shots,
            score: player.match_score,
        }),
    }
}

pub(crate) fn live_player_frames(players: &[SaPlayerFrame]) -> Vec<LivePlayerFrame> {
    players.iter().map(live_player_frame).collect()
}

fn live_touch_event(event: &SaTouchEvent) -> LiveTouchEvent {
    LiveTouchEvent {
        timing: live_event_timing(event.timing),
        player: (event.has_player != 0).then(|| player_id(event.player_index)),
        is_team_0: event.is_team_0 != 0,
        closest_approach_distance: (event.has_closest_approach_distance != 0)
            .then_some(event.closest_approach_distance),
    }
}

pub(crate) fn live_dodge_refreshed_event(event: &SaDodgeRefreshedEvent) -> LiveDodgeRefreshedEvent {
    LiveDodgeRefreshedEvent {
        timing: live_event_timing(event.timing),
        player: player_id(event.player_index),
        is_team_0: event.is_team_0 != 0,
        counter_value: event.counter_value,
    }
}

fn live_boost_pad_event(event: &SaBoostPadEvent) -> Result<LiveBoostPadEvent, ()> {
    let kind = match SaBoostPadEventKind::from_raw(event.kind).ok_or(())? {
        SaBoostPadEventKind::PickedUp => LiveBoostPadEventKind::PickedUp,
        SaBoostPadEventKind::Available => LiveBoostPadEventKind::Available,
    };
    Ok(LiveBoostPadEvent {
        timing: live_event_timing(event.timing),
        pad_id: event.pad_id.to_string(),
        kind,
        sequence: event.sequence,
        player: (event.has_player != 0).then(|| player_id(event.player_index)),
    })
}

fn live_goal_event(event: &SaGoalEvent) -> LiveGoalEvent {
    LiveGoalEvent {
        timing: live_event_timing(event.timing),
        scoring_team_is_team_0: event.scoring_team_is_team_0 != 0,
        player: (event.has_player != 0).then(|| player_id(event.player_index)),
        team_zero_score: (event.has_team_zero_score != 0).then_some(event.team_zero_score),
        team_one_score: (event.has_team_one_score != 0).then_some(event.team_one_score),
    }
}

fn live_player_stat_event(event: &SaPlayerStatEvent) -> Result<LivePlayerStatEvent, ()> {
    let kind = match SaPlayerStatEventKind::from_raw(event.kind).ok_or(())? {
        SaPlayerStatEventKind::Shot => LivePlayerStatEventKind::Shot,
        SaPlayerStatEventKind::Save => LivePlayerStatEventKind::Save,
        SaPlayerStatEventKind::Assist => LivePlayerStatEventKind::Assist,
    };
    Ok(LivePlayerStatEvent {
        timing: live_event_timing(event.timing),
        player: player_id(event.player_index),
        is_team_0: event.is_team_0 != 0,
        kind,
        shot_ball: (event.has_shot_ball != 0).then(|| rigid_body(event.shot_ball)),
        shot_player: (event.has_shot_player != 0).then(|| rigid_body(event.shot_player)),
    })
}

pub(crate) fn live_demolish_event(event: &SaDemolishEvent) -> LiveDemolishEvent {
    LiveDemolishEvent {
        timing: live_event_timing(event.timing),
        attacker: player_id(event.attacker_index),
        victim: player_id(event.victim_index),
        attacker_velocity: vec3(event.attacker_velocity),
        victim_velocity: vec3(event.victim_velocity),
        victim_location: vec3(event.victim_location),
        active_duration_seconds: event.active_duration_seconds,
    }
}

pub(crate) fn live_explicit_events(
    events: &SaFrameEventSlices<'_>,
) -> Result<LiveExplicitEvents, ()> {
    Ok(LiveExplicitEvents {
        touches: events.touches.iter().map(live_touch_event).collect(),
        dodge_refreshes: events
            .dodge_refreshes
            .iter()
            .map(live_dodge_refreshed_event)
            .collect(),
        boost_pad_events: events
            .boost_pad_events
            .iter()
            .map(live_boost_pad_event)
            .collect::<Result<Vec<_>, ()>>()?,
        goals: events.goals.iter().map(live_goal_event).collect(),
        player_stat_events: events
            .player_stat_events
            .iter()
            .map(live_player_stat_event)
            .collect::<Result<Vec<_>, ()>>()?,
        demolishes: events.demolishes.iter().map(live_demolish_event).collect(),
    })
}

pub(crate) fn live_frame_data(frame: &SaLiveFrame) -> LiveFrame {
    LiveFrame {
        frame_number: frame.frame_number,
        time: frame.time,
        dt: frame.dt,
        seconds_remaining: (frame.has_seconds_remaining != 0).then_some(frame.seconds_remaining),
        game_state: (frame.has_game_state != 0).then_some(frame.game_state),
        kickoff_countdown_time: (frame.has_kickoff_countdown_time != 0)
            .then_some(frame.kickoff_countdown_time),
        ball_has_been_hit: (frame.has_ball_has_been_hit != 0)
            .then_some(frame.ball_has_been_hit != 0),
        team_zero_score: (frame.has_team_zero_score != 0).then_some(frame.team_zero_score),
        team_one_score: (frame.has_team_one_score != 0).then_some(frame.team_one_score),
        possession_team_is_team_0: (frame.has_possession_team != 0)
            .then_some(frame.possession_team_is_team_0 != 0),
        scored_on_team_is_team_0: (frame.has_scored_on_team != 0)
            .then_some(frame.scored_on_team_is_team_0 != 0),
        live_play: (frame.has_live_play != 0).then_some(frame.live_play != 0),
        ball: (frame.has_ball != 0).then(|| rigid_body(frame.ball)),
        players: Vec::new(),
        events: LiveExplicitEvents::default(),
    }
}

/// Replays carry `CarComponent_Dodge_TA:DodgeTorque` as an integer vector that
/// boxcars divides by 100, so the replay value is the game's torque / 100.
pub(crate) const DODGE_TORQUE_REPLAY_UNITS_PER_GAME_UNIT: f32 = 0.01;

/// Attaches each sidecar dodge torque to its player in replay units. Rejects an
/// entry for an unknown or repeated player index or with a non-finite component.
pub(crate) fn apply_dodge_torques(
    frame: &mut LiveFrame,
    torques: &[SaPlayerDodgeTorque],
) -> Result<(), ()> {
    let mut seen = HashSet::new();
    for entry in torques {
        let SaVec3 { x, y, z } = entry.torque;
        if !seen.insert(entry.player_index) || ![x, y, z].iter().all(|v| v.is_finite()) {
            return Err(());
        }
        let player = frame
            .players
            .iter_mut()
            .find(|player| player.player_index == entry.player_index)
            .ok_or(())?;
        let scale = DODGE_TORQUE_REPLAY_UNITS_PER_GAME_UNIT;
        player.dodge_torque = Some([x * scale, y * scale, z * scale]);
    }
    Ok(())
}

pub(crate) fn live_frame_from_abi(
    frame: &SaLiveFrame,
    players: &[SaPlayerFrame],
    explicit_events: &SaFrameEventSlices<'_>,
) -> Result<LiveFrame, ()> {
    Ok(LiveFrame {
        players: live_player_frames(players),
        events: live_explicit_events(explicit_events)?,
        ..live_frame_data(frame)
    })
}

pub(crate) fn sa_air_dribble_snapshot(
    snapshot: &AirDribbleSnapshot,
    duration_end_time: f32,
) -> SaAirDribbleSnapshot {
    SaAirDribbleSnapshot {
        start_frame: snapshot.start_frame as u64,
        player_index: player_index(&snapshot.player_id),
        touch_count: snapshot.touch_count,
        duration: (duration_end_time - snapshot.start_time).max(0.0),
        ball_advance: snapshot.ball_advance,
        ball_distance: snapshot.ball_distance,
        is_team_0: snapshot.is_team_0 as u8,
        qualified: snapshot.qualified as u8,
    }
}

#[cfg(test)]
#[path = "abi_convert_tests.rs"]
mod tests;
