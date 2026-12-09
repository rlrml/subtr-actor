use super::*;
use crate::util::debug_key::cmp_player_ids;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MovementSpeedBand {
    Slow,
    Boost,
    Supersonic,
}

impl MovementSpeedBand {
    fn as_label_value(self) -> &'static str {
        match self {
            Self::Slow => "slow",
            Self::Boost => "boost",
            Self::Supersonic => "supersonic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MovementClassification {
    speed_band: MovementSpeedBand,
    height_band: PlayerVerticalBand,
}

/// A change in a player's movement classification.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct MovementEvent {
    pub time: f32,
    pub frame: usize,
    pub end_time: f32,
    pub end_frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub dt: f32,
    pub speed: f32,
    pub distance: f32,
    pub speed_band: String,
    pub height_band: String,
}

impl MovementEvent {
    fn absorb_fields(
        &mut self,
        time: f32,
        frame: usize,
        player_position: Option<[f32; 3]>,
        dt: f32,
        speed: f32,
        distance: f32,
    ) {
        self.end_time = time;
        self.end_frame = frame;
        self.player_position = player_position;
        let combined_dt = self.dt + dt;
        if combined_dt > 0.0 {
            self.speed = (self.speed * self.dt + speed * dt) / combined_dt;
        }
        self.dt = combined_dt;
        self.distance += distance;
    }
}

/// Tracks per-player movement classification and stats.
#[derive(Debug, Clone, Default)]
pub struct MovementCalculator {
    player_teams: HashMap<PlayerId, bool>,
    previous_positions: HashMap<PlayerId, glam::Vec3>,
    events: EventStream<MovementEvent>,
    pending_events: HashMap<PlayerId, PendingMovementEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MovementEventState {
    is_team_0: bool,
    classification: MovementClassification,
}

#[derive(Debug, Clone, PartialEq)]
struct PendingMovementEvent {
    state: MovementEventState,
    event: MovementEvent,
}

impl MovementCalculator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[MovementEvent] {
        self.events.all()
    }

    pub fn new_events(&self) -> &[MovementEvent] {
        self.events.new_events()
    }

    /// The in-progress (not yet committed) coalescing events, one per active
    /// player, in deterministic order. These keep mutating frame-to-frame until
    /// the player's classification changes, so consumers that accumulate
    /// incrementally must overlay these on top of the committed [`events`] each
    /// frame rather than folding them in permanently.
    ///
    /// [`events`]: Self::events
    pub fn pending_events(&self) -> Vec<MovementEvent> {
        self.pending_events_sorted_refs()
            .into_iter()
            .cloned()
            .collect()
    }

    pub(crate) fn pending_events_sorted_refs(&self) -> Vec<&MovementEvent> {
        let mut pending: Vec<_> = self
            .pending_events
            .values()
            .map(|pending| &pending.event)
            .collect();
        pending.sort_by(|left, right| {
            left.frame
                .cmp(&right.frame)
                .then_with(|| cmp_player_ids(&left.player, &right.player))
        });
        pending
    }

    pub fn projected_events(&self) -> Vec<MovementEvent> {
        let mut events = self.events.all().to_vec();
        events.extend(self.pending_events());
        events
    }

    pub fn flush_pending_events(&mut self) {
        let mut pending: Vec<_> = self
            .pending_events
            .drain()
            .map(|(_, pending)| pending)
            .collect();
        pending.sort_by(|left, right| {
            left.event
                .frame
                .cmp(&right.event.frame)
                .then_with(|| cmp_player_ids(&left.event.player, &right.event.player))
        });
        self.events
            .extend(pending.into_iter().map(|pending| pending.event));
    }

    fn classify_movement(speed: f32, height_band: PlayerVerticalBand) -> MovementClassification {
        let speed_band = if speed >= SUPERSONIC_SPEED_THRESHOLD {
            MovementSpeedBand::Supersonic
        } else if speed >= BOOST_SPEED_THRESHOLD {
            MovementSpeedBand::Boost
        } else {
            MovementSpeedBand::Slow
        };

        MovementClassification {
            speed_band,
            height_band,
        }
    }

    pub fn update(
        &mut self,
        frame: &FrameInfo,
        players: &PlayerFrameState,
        vertical_state: &PlayerVerticalState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        if !live_play_state.counts_toward_player_motion() {
            self.flush_pending_events();
            for player in &players.players {
                if let Some(position) = player.position() {
                    if let Some(prev) = self.previous_positions.get_mut(&player.player_id) {
                        *prev = position;
                    } else {
                        self.previous_positions
                            .insert(player.player_id.clone(), position);
                    }
                }
            }
            return Ok(());
        }

        if !self.pending_events.is_empty() {
            self.flush_pending_events_for_missing_players(&players.players);
        }

        if frame.dt == 0.0 {
            for player in &players.players {
                if let Some(position) = player.position() {
                    if let Some(prev) = self.previous_positions.get_mut(&player.player_id) {
                        *prev = position;
                    } else {
                        self.previous_positions
                            .insert(player.player_id.clone(), position);
                    }
                }
            }
            return Ok(());
        }

        for player in &players.players {
            if let Some(team) = self.player_teams.get_mut(&player.player_id) {
                *team = player.is_team_0;
            } else {
                self.player_teams
                    .insert(player.player_id.clone(), player.is_team_0);
            }
            let Some(position) = player.position() else {
                self.flush_pending_event_for_player(&player.player_id);
                continue;
            };
            let speed = player.speed().unwrap_or(0.0);
            let distance =
                if let Some(previous_position) = self.previous_positions.get(&player.player_id) {
                    position.distance(*previous_position)
                } else {
                    0.0
                };

            let height_band = vertical_state
                .band_for_player(&player.player_id)
                .unwrap_or_else(|| PlayerVerticalBand::from_height(position.z));
            let classification = Self::classify_movement(speed, height_band);
            let state = MovementEventState {
                is_team_0: player.is_team_0,
                classification,
            };
            self.record_sample(
                frame,
                &player.player_id,
                Some(position.to_array()),
                state,
                speed,
                distance,
            );

            if let Some(prev) = self.previous_positions.get_mut(&player.player_id) {
                *prev = position;
            } else {
                self.previous_positions
                    .insert(player.player_id.clone(), position);
            }
        }

        Ok(())
    }

    fn record_sample(
        &mut self,
        frame: &FrameInfo,
        player: &PlayerId,
        player_position: Option<[f32; 3]>,
        state: MovementEventState,
        speed: f32,
        distance: f32,
    ) {
        if let Some(pending) = self.pending_events.get_mut(player) {
            if pending.state == state {
                pending.event.absorb_fields(
                    frame.time,
                    frame.frame_number,
                    player_position,
                    frame.dt,
                    speed,
                    distance,
                );
                return;
            }
            let event = MovementEvent {
                time: frame.time,
                frame: frame.frame_number,
                end_time: frame.time,
                end_frame: frame.frame_number,
                player: player.clone(),
                player_position,
                is_team_0: state.is_team_0,
                dt: frame.dt,
                speed,
                distance,
                speed_band: state.classification.speed_band.as_label_value().to_owned(),
                height_band: state.classification.height_band.as_label().value.to_owned(),
            };
            let previous = std::mem::replace(pending, PendingMovementEvent { state, event });
            self.events.push(previous.event);
            return;
        }

        let event = MovementEvent {
            time: frame.time,
            frame: frame.frame_number,
            end_time: frame.time,
            end_frame: frame.frame_number,
            player: player.clone(),
            player_position,
            is_team_0: state.is_team_0,
            dt: frame.dt,
            speed,
            distance,
            speed_band: state.classification.speed_band.as_label_value().to_owned(),
            height_band: state.classification.height_band.as_label().value.to_owned(),
        };
        self.pending_events
            .insert(player.clone(), PendingMovementEvent { state, event });
    }

    fn flush_pending_event_for_player(&mut self, player_id: &PlayerId) {
        let Some(pending) = self.pending_events.remove(player_id) else {
            return;
        };
        self.events.push(pending.event);
    }

    fn flush_pending_events_for_missing_players(&mut self, active_players: &[PlayerSample]) {
        if self
            .pending_events
            .keys()
            .all(|player_id| active_players.iter().any(|p| &p.player_id == player_id))
        {
            return;
        }
        let missing_players: Vec<_> = self
            .pending_events
            .keys()
            .filter(|player_id| !active_players.iter().any(|p| &p.player_id == *player_id))
            .cloned()
            .collect();
        for player_id in missing_players {
            self.flush_pending_event_for_player(&player_id);
        }
    }
}
