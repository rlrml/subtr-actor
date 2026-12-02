use super::*;

/// A participant must have its hitbox this close to the ball within
/// `FIFTY_FIFTY_REACH_WINDOW_SECONDS` of its credited touch. Touch candidates
/// are ranked by extrapolating the ball backwards with its post-hit velocity,
/// which can credit a car beside the real hitter that never reached the ball.
const FIFTY_FIFTY_MAX_REACH_GAP: f32 = 40.0;
const FIFTY_FIFTY_REACH_WINDOW_SECONDS: f32 = 0.1;
const FIFTY_FIFTY_REACH_SWEEP_STEPS: usize = 4;

/// Maintains shared 50/50 contest state for downstream consumers.
#[derive(Default)]
pub struct FiftyFiftyStateCalculator {
    active_event: Option<ActiveFiftyFifty>,
    active_reach: Vec<ParticipantReach>,
    last_resolved_event: Option<FiftyFiftyEvent>,
    pending_initial_touch: Option<PendingFiftyFiftyTouch>,
    kickoff_touch_window_open: bool,
    recent_samples: VecDeque<ReachSample>,
    recent_touches: VecDeque<TouchEvent>,
    recent_reports: VecDeque<(PlayerId, f32)>,
    tied_participants: Option<TiedParticipants>,
}

/// Competing teammates credited at exactly the same sampled contact time.
struct TiedParticipants {
    players: PlayerFrameState,
    candidates: [Vec<TouchEvent>; 2],
    deadline: f32,
}

impl TiedParticipants {
    fn select(
        &self,
        team: usize,
        original: &Option<PlayerId>,
        reports: &VecDeque<(PlayerId, f32)>,
    ) -> Option<&TouchEvent> {
        let candidates = &self.candidates[team];
        let fallback = candidates.iter().find(|touch| &touch.player == original)?;
        let mut latest = None;
        let mut choice = fallback;
        for touch in candidates {
            // Find the report for this touch, ignoring later taps by the same car.
            let Some((_, time)) = reports
                .iter()
                .filter(|(player, time)| {
                    Some(player) == touch.player.as_ref()
                        && (*time - touch.time).abs() <= FIFTY_FIFTY_REACH_WINDOW_SECONDS
                })
                .min_by(|(_, a), (_, b)| (a - touch.time).abs().total_cmp(&(b - touch.time).abs()))
            else {
                continue;
            };
            if latest.is_none_or(|previous| *time > previous) {
                latest = Some(*time);
                choice = touch;
            } else if latest == Some(*time) {
                // A replay can batch two players' increments in either order.
                choice = fallback;
            }
        }
        Some(choice)
    }
}

#[derive(Clone)]
struct ReachSample {
    time: f32,
    ball_position: glam::Vec3,
    players: Vec<(PlayerId, boxcars::RigidBody, CarHitbox)>,
}

#[derive(Clone)]
struct ParticipantReach {
    player: PlayerId,
    touch_time: f32,
    min_gap: f32,
}

impl ParticipantReach {
    fn include_segment(&mut self, previous: &ReachSample, current: &ReachSample) {
        if current.time < self.touch_time - FIFTY_FIFTY_REACH_WINDOW_SECONDS
            || previous.time > self.touch_time + FIFTY_FIFTY_REACH_WINDOW_SECONDS
        {
            return;
        }
        let body_in = |sample: &ReachSample| {
            sample
                .players
                .iter()
                .find(|(player, _, _)| player == &self.player)
                .map(|(_, body, hitbox)| (*body, *hitbox))
        };
        let (Some((previous_body, _)), Some((current_body, hitbox))) =
            (body_in(previous), body_in(current))
        else {
            return;
        };
        for step in 0..=FIFTY_FIFTY_REACH_SWEEP_STEPS {
            let fraction = step as f32 / FIFTY_FIFTY_REACH_SWEEP_STEPS as f32;
            let mut body = current_body;
            body.location = glam_to_vec(
                &vec_to_glam(&previous_body.location)
                    .lerp(vec_to_glam(&current_body.location), fraction),
            );
            body.rotation = glam_to_quat(
                &quat_to_glam(&previous_body.rotation)
                    .slerp(quat_to_glam(&current_body.rotation), fraction),
            );
            let ball_position = previous.ball_position.lerp(current.ball_position, fraction);
            if let Some(gap) = car_hitbox_ball_contact_gap(ball_position, &body, hitbox) {
                self.min_gap = self.min_gap.min(gap);
            }
        }
    }

    fn window_closed(&self, time: f32) -> bool {
        time > self.touch_time + FIFTY_FIFTY_REACH_WINDOW_SECONDS
    }

    /// Unmeasured (no ball or car samples) counts as reached.
    fn reached_ball(&self) -> bool {
        !self.min_gap.is_finite() || self.min_gap <= FIFTY_FIFTY_MAX_REACH_GAP
    }
}

#[derive(Clone)]
struct PendingFiftyFiftyTouch {
    touch: TouchEvent,
    is_kickoff: bool,
}

impl FiftyFiftyStateCalculator {
    pub fn new() -> Self {
        Self::default()
    }

    fn reset(&mut self) {
        self.active_event = None;
        self.active_reach.clear();
        self.pending_initial_touch = None;
        self.recent_samples.clear();
        self.recent_touches.clear();
        self.recent_reports.clear();
        self.tied_participants = None;
    }

    fn record_reach_sample(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
    ) {
        let Some(ball_position) = ball.position() else {
            return;
        };
        let sample = ReachSample {
            time: frame.time,
            ball_position,
            players: players
                .players
                .iter()
                .filter_map(|player| {
                    Some((player.player_id.clone(), player.rigid_body?, player.hitbox))
                })
                .collect(),
        };
        if let Some(previous) = self.recent_samples.back() {
            for reach in &mut self.active_reach {
                reach.include_segment(previous, &sample);
            }
        }
        self.recent_samples.push_back(sample);
        while self.tied_participants.is_none()
            && self.recent_samples.front().is_some_and(|oldest| {
                frame.time - oldest.time
                    > FIFTY_FIFTY_CONTINUATION_TOUCH_WINDOW_SECONDS
                        + FIFTY_FIFTY_REACH_WINDOW_SECONDS
            })
        {
            self.recent_samples.pop_front();
        }
    }

    fn start_reach_tracking(&mut self) {
        let Some(active) = self.active_event.as_ref() else {
            return;
        };
        self.active_reach = [
            (&active.team_zero_player, active.team_zero_touch_time),
            (&active.team_one_player, active.team_one_touch_time),
        ]
        .into_iter()
        .filter_map(|(player, touch_time)| {
            Some(ParticipantReach {
                player: player.clone()?,
                touch_time: touch_time?,
                min_gap: f32::INFINITY,
            })
        })
        .collect();
        for reach in &mut self.active_reach {
            for (previous, current) in self
                .recent_samples
                .iter()
                .zip(self.recent_samples.iter().skip(1))
            {
                reach.include_segment(previous, current);
            }
        }
    }

    fn track_participants(&mut self, players: &PlayerFrameState) {
        self.start_reach_tracking();
        let Some(active) = self.active_event.as_ref() else {
            return;
        };
        let candidates = [
            (
                true,
                active.team_zero_touch_frame,
                active.team_zero_touch_time,
            ),
            (
                false,
                active.team_one_touch_frame,
                active.team_one_touch_time,
            ),
        ]
        .map(|(team, frame, time)| {
            self.recent_touches
                .iter()
                .filter(|event| {
                    event.team_is_team_0 == team
                        && Some(event.frame) == frame
                        && Some(event.time) == time
                })
                .cloned()
                .collect::<Vec<_>>()
        });
        self.tied_participants =
            candidates
                .iter()
                .any(|side| side.len() > 1)
                .then(|| TiedParticipants {
                    players: players.clone(),
                    candidates,
                    deadline: active.last_touch_time + FIFTY_FIFTY_REACH_WINDOW_SECONDS,
                });
    }

    fn resolve_ties(&mut self, frame: &FrameInfo) {
        let Some(tied) = self
            .tied_participants
            .take_if(|tied| frame.time >= tied.deadline)
        else {
            return;
        };
        let Some(active) = self.active_event.as_ref() else {
            return;
        };
        let (Some(zero), Some(one)) = (
            tied.select(0, &active.team_zero_player, &self.recent_reports),
            tied.select(1, &active.team_one_player, &self.recent_reports),
        ) else {
            return;
        };
        if zero.player == active.team_zero_player && one.player == active.team_one_player {
            return;
        }
        let Some(updated) = FiftyFiftyCalculator::from_touch_pair(
            frame,
            &tied.players,
            zero,
            one,
            active.is_kickoff,
        ) else {
            return;
        };
        let previous = self.active_event.replace(ActiveFiftyFifty {
            start_frame: active.start_frame,
            start_time: active.start_time,
            last_touch_time: active.last_touch_time,
            last_touch_frame: active.last_touch_frame,
            ..updated
        });
        let old_reach = std::mem::take(&mut self.active_reach);
        self.start_reach_tracking();
        if self.active_reach.iter().any(|r| !r.reached_ball()) {
            self.active_event = previous;
            self.active_reach = old_reach;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_from_input(
        &mut self,
        input: &FrameInput,
        frame: &FrameInfo,
        gameplay: &GameplayState,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_state: &TouchState,
        possession_state: &PossessionState,
        live_play_state: &LivePlayState,
    ) -> FiftyFiftyState {
        self.recent_reports
            .extend(input.reported_ball_contacts.iter().cloned());
        self.update(
            frame,
            gameplay,
            ball,
            players,
            touch_state,
            possession_state,
            live_play_state,
        )
    }

    fn maybe_resolve_active_event(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        possession_state: &PossessionState,
    ) -> Option<FiftyFiftyEvent> {
        let active = self.active_event.as_ref()?;
        let age = (frame.time - active.last_touch_time).max(0.0);
        if age < FIFTY_FIFTY_RESOLUTION_DELAY_SECONDS {
            return None;
        }

        let winning_team_is_team_0 = FiftyFiftyCalculator::winning_team_from_ball(active, ball);
        let possession_team_is_team_0 = possession_state.current_team_is_team_0;
        let should_resolve = winning_team_is_team_0.is_some()
            || possession_team_is_team_0.is_some()
            || age >= FIFTY_FIFTY_MAX_DURATION_SECONDS;
        if !should_resolve {
            return None;
        }

        let active = self.active_event.take()?;
        self.active_reach.clear();
        let event = FiftyFiftyEvent {
            start_time: active.start_time,
            start_frame: active.start_frame,
            resolve_time: frame.time,
            resolve_frame: frame.frame_number,
            is_kickoff: active.is_kickoff,
            team_zero_player: active.team_zero_player,
            team_one_player: active.team_one_player,
            team_zero_touch_time: active.team_zero_touch_time,
            team_zero_touch_frame: active.team_zero_touch_frame,
            team_zero_dodge_contact: active.team_zero_dodge_contact,
            team_one_touch_time: active.team_one_touch_time,
            team_one_touch_frame: active.team_one_touch_frame,
            team_one_dodge_contact: active.team_one_dodge_contact,
            team_zero_position: active.team_zero_position,
            team_one_position: active.team_one_position,
            midpoint: active.midpoint,
            plane_normal: active.plane_normal,
            winning_team_is_team_0,
            possession_team_is_team_0,
        };
        self.last_resolved_event = Some(event.clone());
        Some(event)
    }

    fn update_active_last_touch_from_continuation(
        frame: &FrameInfo,
        active_event: &mut ActiveFiftyFifty,
        touch_events: &[TouchEvent],
    ) {
        let age = (frame.time - active_event.last_touch_time).max(0.0);
        if age > FIFTY_FIFTY_CONTINUATION_TOUCH_WINDOW_SECONDS {
            return;
        }
        let Some(touch) = active_event.latest_continuation_touch(touch_events) else {
            return;
        };
        active_event.last_touch_time = touch.time;
        active_event.last_touch_frame = touch.frame;
    }

    fn touch_pair_in_initial_window(previous: &TouchEvent, current: &TouchEvent) -> bool {
        current.frame >= previous.frame
            && current.time >= previous.time
            && current.time - previous.time <= FIFTY_FIFTY_CONTINUATION_TOUCH_WINDOW_SECONDS
    }

    fn contested_touch_from_pending(
        frame: &FrameInfo,
        players: &PlayerFrameState,
        pending: &PendingFiftyFiftyTouch,
        touch_events: &[TouchEvent],
        is_kickoff: bool,
    ) -> Option<ActiveFiftyFifty> {
        let latest_opposing_touch = touch_events
            .iter()
            .filter(|touch| touch.team_is_team_0 != pending.touch.team_is_team_0)
            .filter(|touch| Self::touch_pair_in_initial_window(&pending.touch, touch))
            .max_by(|left, right| TouchEvent::timestamp_ordering(left, right))?;

        let combined_touches = vec![pending.touch.clone(), latest_opposing_touch.clone()];
        let mut active = FiftyFiftyCalculator::contested_touch(
            frame,
            players,
            &combined_touches,
            pending.is_kickoff || is_kickoff,
        )?;
        active.start_time = pending.touch.time.min(latest_opposing_touch.time);
        active.start_frame = pending.touch.frame.min(latest_opposing_touch.frame);
        Some(active)
    }

    fn pending_touch_from_events(
        touch_events: &[TouchEvent],
        is_kickoff: bool,
    ) -> Option<PendingFiftyFiftyTouch> {
        touch_events
            .iter()
            .max_by(|left, right| TouchEvent::timestamp_ordering(left, right))
            .cloned()
            .map(|touch| PendingFiftyFiftyTouch { touch, is_kickoff })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        frame: &FrameInfo,
        gameplay: &GameplayState,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_state: &TouchState,
        possession_state: &PossessionState,
        live_play_state: &LivePlayState,
    ) -> FiftyFiftyState {
        if FiftyFiftyCalculator::kickoff_phase_active(gameplay) {
            self.kickoff_touch_window_open = true;
        }

        if !live_play_state.counts_toward_player_motion() {
            self.reset();
            return FiftyFiftyState {
                active_event: None,
                resolved_events: Vec::new(),
                last_resolved_event: self.last_resolved_event.clone(),
            };
        }

        let oldest = frame.time
            - FIFTY_FIFTY_CONTINUATION_TOUCH_WINDOW_SECONDS
            - 2.0 * FIFTY_FIFTY_REACH_WINDOW_SECONDS;
        self.recent_touches.retain(|e| e.time >= oldest);
        self.recent_reports.retain(|(_, t)| *t >= oldest);
        self.recent_touches
            .extend(touch_state.touch_events.iter().cloned());
        self.record_reach_sample(frame, ball, players);
        self.resolve_ties(frame);
        if self
            .active_reach
            .iter()
            .any(|reach| reach.window_closed(frame.time) && !reach.reached_ball())
        {
            self.active_event = None;
            self.active_reach.clear();
            self.tied_participants = None;
        }

        let has_touch = !touch_state.touch_events.is_empty();
        let has_contested_touch = touch_state
            .touch_events
            .iter()
            .any(|touch| touch.team_is_team_0)
            && touch_state
                .touch_events
                .iter()
                .any(|touch| !touch.team_is_team_0);

        if let Some(active_event) = self.active_event.as_mut() {
            Self::update_active_last_touch_from_continuation(
                frame,
                active_event,
                &touch_state.touch_events,
            );
        }

        let mut resolved_events = Vec::new();
        if let Some(event) = self.maybe_resolve_active_event(frame, ball, possession_state) {
            resolved_events.push(event);
        }

        if has_contested_touch {
            if self.active_event.is_none() {
                self.active_event = FiftyFiftyCalculator::contested_touch(
                    frame,
                    players,
                    &touch_state.touch_events,
                    self.kickoff_touch_window_open,
                );
                if self.active_event.is_some() {
                    self.pending_initial_touch = None;
                    self.track_participants(players);
                }
            }
        } else if has_touch {
            if self.active_event.is_none() {
                if let Some(pending) = self.pending_initial_touch.as_ref() {
                    self.active_event = Self::contested_touch_from_pending(
                        frame,
                        players,
                        pending,
                        &touch_state.touch_events,
                        self.kickoff_touch_window_open,
                    );
                }
                if self.active_event.is_some() {
                    self.pending_initial_touch = None;
                    self.track_participants(players);
                } else {
                    self.pending_initial_touch = Self::pending_touch_from_events(
                        &touch_state.touch_events,
                        self.kickoff_touch_window_open,
                    );
                }
            }
            if let Some(active_event) = self.active_event.as_mut() {
                Self::update_active_last_touch_from_continuation(
                    frame,
                    active_event,
                    &touch_state.touch_events,
                );
            }
        }

        if has_touch {
            self.kickoff_touch_window_open = false;
        }

        FiftyFiftyState {
            active_event: self.active_event.clone(),
            resolved_events,
            last_resolved_event: self.last_resolved_event.clone(),
        }
    }
}

#[cfg(test)]
#[path = "fifty_fifty_state_tests.rs"]
mod tests;
