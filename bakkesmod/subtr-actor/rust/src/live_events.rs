use super::*;

pub(crate) use subtr_actor_live::{
    LiveEventGenerator as SaLiveEventGenerator, LiveEventHistory as SaLiveEventHistory, player_id,
    player_index,
};

#[cfg(test)]
pub(crate) fn frame_info(frame: &SaLiveFrame) -> FrameInfo {
    subtr_actor_live::frame_info(&live_frame_data(frame))
}

#[cfg(test)]
pub(crate) fn player_state(players: &[SaPlayerFrame]) -> PlayerFrameState {
    subtr_actor_live::player_state(&live_player_frames(players))
}

#[cfg(test)]
pub(crate) fn explicit_demolish_events(
    frame: &FrameInfo,
    players: &PlayerFrameState,
    events: &[SaDemolishEvent],
) -> Vec<DemolishInfo> {
    let events: Vec<_> = events.iter().map(live_demolish_event).collect();
    subtr_actor_live::explicit_demolish_events(frame, players, &events)
}

pub(crate) fn frame_input_from_live_frame(
    live_events: &mut SaLiveEventGenerator,
    live_event_history: &mut SaLiveEventHistory,
    replay_meta: Option<&ReplayMeta>,
    live_frame: LiveFrame,
    off_ball_refreshes: &[LiveDodgeRefreshedEvent],
    unknown_refreshes: &[LiveDodgeRefreshedEvent],
) -> FrameInput {
    subtr_actor_live::frame_input_from_live_frame_with_refresh_surfaces(
        live_events,
        live_event_history,
        replay_meta,
        live_frame,
        off_ball_refreshes,
        unknown_refreshes,
    )
    .0
}

#[cfg(test)]
pub(crate) fn frame_input(
    engine: &mut SaEngine,
    frame: &SaLiveFrame,
    sampled_players: &[SaPlayerFrame],
    explicit_events: &SaFrameEventSlices<'_>,
) -> FrameInput {
    let live_frame = live_frame_from_abi(frame, sampled_players, explicit_events)
        .expect("test frame should have valid ABI event kinds");
    frame_input_from_live_frame(
        &mut engine.live_events,
        &mut engine.live_event_history,
        engine.live_replay_meta.as_ref(),
        live_frame,
        &[],
        &[],
    )
}

#[cfg(test)]
pub(crate) fn live_replay_meta_signature(
    players: &[SaPlayerFrame],
) -> Vec<(RemoteId, bool, Option<String>)> {
    LiveMatchMeta::from_player_frames(&live_player_frames(players)).signature()
}

#[cfg(test)]
pub(crate) fn live_replay_meta(players: &[SaPlayerFrame]) -> ReplayMeta {
    LiveMatchMeta::from_player_frames(&live_player_frames(players)).replay_meta()
}

pub(crate) fn sync_live_replay_meta(
    engine: &mut SaEngine,
    players: &[LivePlayerFrame],
) -> subtr_actor::SubtrActorResult<()> {
    if engine.live_replay_meta_initialized
        && players.len() == engine.live_replay_meta_signature.len()
        && players.iter().zip(&engine.live_replay_meta_signature).all(
            |(player, (id, team, name))| {
                player.canonical_player_id() == *id
                    && player.is_team_0 == *team
                    && player.name == *name
            },
        )
    {
        return Ok(());
    }

    let roster = LiveMatchMeta::from_player_frames(players);
    let signature = roster.signature();
    let replay_meta = roster.replay_meta();
    engine.graph.on_replay_meta(&replay_meta)?;
    engine.live_replay_meta_initialized = true;
    engine.timeline_frames.roster(&replay_meta);
    engine.live_replay_meta = Some(replay_meta);
    engine.live_replay_meta_signature = signature;
    Ok(())
}

pub(crate) fn has_duplicate_player_indices(players: &[SaPlayerFrame]) -> bool {
    let mut seen = HashSet::new();
    players
        .iter()
        .any(|player| !seen.insert(player.player_index))
}
