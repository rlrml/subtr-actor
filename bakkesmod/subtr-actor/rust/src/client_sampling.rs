use super::*;
use subtr_actor::boost_pad_locations::standard_soccar_boost_pad_layout;
use subtr_actor::vec_to_glam;

const PAD_COUNT: usize = 34;
const MAX_CAR_PREDICTION_SECONDS: f32 = 0.1;

struct SampledCar {
    is_team_0: bool,
    body: RigidBody,
    boost_amount: f32,
    received_at: f32,
}

#[derive(Clone, Copy, Default)]
struct PadSample {
    occupied: bool,
    ready_at: f32,
    observed: bool,
}

#[derive(Default)]
pub(crate) struct ClientSample {
    scores: Option<(i32, i32)>,
    stats: HashMap<u32, LiveMatchStats>,
    cars: HashMap<u32, SampledCar>,
    recent_pads: HashMap<String, f32>,
    pad_samples: Option<[PadSample; PAD_COUNT]>,
    pending_demos: Vec<LiveDemolishEvent>,
    recent_demos: HashMap<RemoteId, f32>,
    ball: Option<RigidBody>,
    hit_team: Option<bool>,
    ball_hit: Option<bool>,
    pickup_sequence: u8,
}

impl ClientSample {
    /// Remote rigid bodies are held between network updates while the ball keeps moving.
    pub(crate) fn advance_remote_cars(&self, frame: &mut LiveFrame, local: u32) {
        for player in &mut frame.players {
            let Some(car) = self.cars.get(&player.player_index) else {
                continue;
            };
            let elapsed = (frame.time - car.received_at).min(MAX_CAR_PREDICTION_SECONDS);
            if player.player_index == local || car.body.sleeping || elapsed <= 0.0 {
                continue;
            }
            if let (Some(body), Some(velocity)) = (
                &mut player.rigid_body,
                car.body.linear_velocity.map(|v| vec_to_glam(&v)),
            ) && velocity.is_finite()
            {
                body.location = subtr_actor::glam_to_vec(
                    &(vec_to_glam(&car.body.location) + velocity * elapsed),
                );
            }
        }
    }

    fn demolisher(&self, victim: &LivePlayerFrame, frame: &LiveFrame) -> Option<LiveDemolishEvent> {
        let target = self.cars.get(&victim.player_index)?;
        let target_velocity = target.body.linear_velocity?;
        let mut candidates = self
            .cars
            .iter()
            .filter_map(|(&index, car)| {
                if car.is_team_0 == target.is_team_0
                    || !frame
                        .players
                        .iter()
                        .any(|p| p.player_index == index && p.rigid_body.is_some())
                {
                    return None;
                }
                let velocity = car.body.linear_velocity?;
                let v = vec_to_glam(&velocity);
                let offset = vec_to_glam(&target.body.location) - vec_to_glam(&car.body.location);
                let direction = offset.try_normalize()?;
                let closing = (v - vec_to_glam(&target_velocity)).dot(direction);
                let distance = offset.length();
                (v.length() >= 2100.0
                    && v.dot(direction) > 500.0
                    && closing > 300.0
                    && distance <= 175.0 + closing * frame.dt.min(0.05))
                .then_some((distance, index, velocity))
            })
            .collect::<Vec<_>>();
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        let &(distance, index, attacker_velocity) = candidates.first()?;
        if candidates
            .get(1)
            .is_some_and(|other| other.0 < distance + 35.0)
        {
            return None;
        }
        Some(LiveDemolishEvent {
            timing: Default::default(),
            attacker: player_id(index),
            victim: victim.canonical_player_id(),
            attacker_velocity,
            victim_velocity: target_velocity,
            victim_location: target.body.location,
            active_duration_seconds: 3.0,
        })
    }

    fn collect_demos(&self, frame: &mut LiveFrame, next: &mut Self) {
        next.recent_demos = self
            .recent_demos
            .iter()
            .filter(|(_, time)| frame.time - **time < 1.0)
            .map(|(id, time)| (id.clone(), *time))
            .collect();
        frame.events.demolishes.retain(|demo| {
            next.recent_demos
                .insert(demo.victim.clone(), frame.time)
                .is_none()
        });
        let mut pending = self.pending_demos.clone();
        if frame.dt > 0.0
            && frame.dt < 0.15
            && frame.ball.is_some()
            && frame.live_play != Some(false)
            && frame.ball_has_been_hit == Some(true)
            && frame.game_state != Some(subtr_actor::GAME_STATE_GOAL_SCORED_REPLAY)
        {
            for victim in frame
                .players
                .iter()
                .filter(|p| p.rigid_body.is_none() && p.match_stats.is_some())
            {
                if let Some(mut demo) = self.demolisher(victim, frame) {
                    demo.timing = LiveEventTiming {
                        frame_and_time: Some((frame.frame_number, frame.time)),
                        seconds_remaining: frame.seconds_remaining,
                    };
                    pending.push(demo);
                }
            }
        }
        for demo in pending {
            if next.recent_demos.contains_key(&demo.victim) {
                continue;
            }
            let contact = demo.timing.frame_and_time.unwrap().1;
            if frame.time - contact < 0.2 {
                next.pending_demos.push(demo);
            } else {
                next.recent_demos.insert(demo.victim.clone(), frame.time);
                frame.events.demolishes.push(demo);
            }
        }
    }

    fn boost_pad(&self, player: &LivePlayerFrame, dt: f32) -> Option<String> {
        let prev = self.cars.get(&player.player_index)?;
        let body = player.rigid_body?;
        let pos = vec_to_glam(&body.location);
        if prev.boost_amount < 0.0
            || player.boost_amount <= prev.boost_amount + 0.5
            || !(0.0..0.15).contains(&dt)
            || pos.distance(vec_to_glam(&prev.body.location)) > 2500.0 * dt + 50.0
        {
            return None;
        }
        standard_soccar_boost_pad_layout()
            .iter()
            .position(|(pad, _)| pos.distance(*pad) <= 230.0)
            .map(|index| (index + 1).to_string())
    }

    fn estimate_pad_crossings(
        &self,
        frame: &LiveFrame,
        events: &mut Vec<LiveBoostPadEvent>,
        next: &mut Self,
    ) {
        let mut pads = next
            .pad_samples
            .unwrap_or([PadSample::default(); PAD_COUNT]);
        let baseline = self.pad_samples.is_none() || frame.dt <= 0.0 || frame.dt >= 0.15;
        let reset = self.ball_hit == Some(true) && frame.ball_has_been_hit == Some(false);
        let countdown = frame.game_state == Some(subtr_actor::GAME_STATE_KICKOFF_COUNTDOWN)
            || frame.live_play == Some(false);
        for (index, (position, size)) in standard_soccar_boost_pad_layout().iter().enumerate() {
            let pad = &mut pads[index];
            let big = *size == subtr_actor::BoostPadSize::Big;
            let cooldown = if big { 10.0 } else { 4.0 };
            if baseline {
                pad.ready_at = frame.time + cooldown;
            } else if reset {
                pad.ready_at = frame.time;
            }
            let radius = if big { 197.0 } else { 165.0 };
            let height = if big { 160.0 } else { 105.0 };
            let nearest = frame
                .players
                .iter()
                .filter_map(|player| {
                    let car = vec_to_glam(&player.rigid_body?.location);
                    let distance = car.truncate().distance_squared(position.truncate());
                    (car.z < height && distance <= radius * radius)
                        .then_some((distance, player, car))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if !pad.observed
                && !pad.occupied
                && frame.time >= pad.ready_at
                && !countdown
                && !baseline
                && let Some((_, player, position)) = nearest
                && player.boost_amount < 0.0
                && self.cars.get(&player.player_index).is_some_and(|car| {
                    vec_to_glam(&car.body.location).distance(position) < 2500.0 * frame.dt + 50.0
                })
            {
                let id = (index + 1).to_string();
                if !events.iter().any(|event| event.pad_id == id) {
                    events.push(LiveBoostPadEvent {
                        timing: Default::default(),
                        pad_id: id,
                        kind: LiveBoostPadEventKind::PickedUp,
                        sequence: 0,
                        player: Some(player.canonical_player_id()),
                    });
                }
            }
            pad.occupied = nearest.is_some();
        }
        next.pad_samples = Some(pads);
    }

    fn contest_touch(&self, frame: &LiveFrame) -> Option<LiveTouchEvent> {
        let team = frame.possession_team_is_team_0?;
        let ball = frame.ball?;
        if !(frame.ball_has_been_hit == Some(true)
            && frame.dt > 0.0
            && frame.dt < 0.1
            && (self.hit_team == Some(!team) || self.ball_hit == Some(false)))
        {
            return None;
        }
        let prev = self.ball?;
        if (vec_to_glam(&ball.linear_velocity?) - vec_to_glam(&prev.linear_velocity?)).length()
            < 60.0
        {
            return None;
        }
        let (_, player) = frame
            .players
            .iter()
            .filter(|p| p.is_team_0 == team)
            .filter_map(|p| {
                let body = p.rigid_body?;
                let hitbox = p
                    .car_body_id
                    .and_then(subtr_actor::car_hitbox_for_body_id)
                    .unwrap_or_else(subtr_actor::default_car_hitbox);
                let (swept, gap) = subtr_actor::touch_candidate_contact_gap_rank_with_hitbox(
                    &ball, &body, hitbox,
                )?;
                (swept <= 8.0 && gap <= 35.0).then_some((
                    vec_to_glam(&body.location).distance(vec_to_glam(&ball.location)),
                    p,
                ))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some(LiveTouchEvent {
            timing: Default::default(),
            player: Some(player.canonical_player_id()),
            is_team_0: team,
            closest_approach_distance: None,
        })
    }

    /// Returns the baseline to commit only after the graph accepts the frame.
    pub(crate) fn derive(&self, frame: &mut LiveFrame, controls_local_to: Option<u32>) -> Self {
        let mut next = Self {
            scores: frame.team_zero_score.zip(frame.team_one_score),
            pickup_sequence: self.pickup_sequence,
            ball: frame.ball,
            hit_team: frame.possession_team_is_team_0,
            ball_hit: frame.ball_has_been_hit,
            recent_pads: self
                .recent_pads
                .iter()
                .filter(|(_, time)| frame.time - **time < 0.5)
                .map(|(pad, t)| (pad.clone(), *t))
                .collect(),
            ..Self::default()
        };
        let scoring_team = self.scores.zip(next.scores).and_then(|((a, b), (c, d))| {
            match (c.checked_sub(a), d.checked_sub(b)) {
                (Some(1), Some(0)) => Some(true),
                (Some(0), Some(1)) => Some(false),
                _ => None,
            }
        });
        self.collect_demos(frame, &mut next);
        if frame.events.touches.is_empty()
            && let Some(touch) = self.contest_touch(frame)
        {
            frame.events.touches.push(touch);
        }
        let mut pads = std::mem::take(&mut frame.events.boost_pad_events);
        // After the first replicated edge, this pad's own state takes precedence over geometry.
        let mut pad_state = self.pad_samples;
        for event in &pads {
            if let Ok(id @ 1..=PAD_COUNT) = event.pad_id.parse::<usize>() {
                pad_state.get_or_insert([PadSample::default(); PAD_COUNT])[id - 1].observed = true;
            }
        }
        next.pad_samples = pad_state;
        let mut scorers = Vec::new();
        for player in &mut frame.players {
            let id = player.canonical_player_id();
            if let Some(stats) = player.match_stats {
                next.stats.insert(player.player_index, stats);
                if let Some(prev) = self.stats.get(&player.player_index) {
                    if scoring_team == Some(player.is_team_0)
                        && stats.goals.checked_sub(prev.goals) == Some(1)
                    {
                        scorers.push(id.clone());
                    }
                    for (a, b, kind) in [
                        (prev.shots, stats.shots, LivePlayerStatEventKind::Shot),
                        (prev.saves, stats.saves, LivePlayerStatEventKind::Save),
                        (prev.assists, stats.assists, LivePlayerStatEventKind::Assist),
                    ] {
                        if b.checked_sub(a) == Some(1) {
                            let shot = kind == LivePlayerStatEventKind::Shot;
                            frame.events.player_stat_events.push(LivePlayerStatEvent {
                                timing: LiveEventTiming::default(),
                                player: id.clone(),
                                is_team_0: player.is_team_0,
                                kind,
                                shot_ball: frame.ball.filter(|_| shot),
                                shot_player: player.rigid_body.filter(|_| shot),
                            });
                        }
                    }
                }
            }
            if controls_local_to.is_some_and(|local| player.player_index != local) {
                player.jump_active = 0;
                player.double_jump_active = 0;
                player.dodge_active = 0;
                player.dodge_torque = None;
            }
            if let Some(body) = player.rigid_body {
                let received_at = self
                    .cars
                    .get(&player.player_index)
                    .filter(|previous| {
                        previous.body == body
                            && previous.is_team_0 == player.is_team_0
                            && frame.time >= previous.received_at
                    })
                    .map_or(frame.time, |previous| previous.received_at);
                next.cars.insert(
                    player.player_index,
                    SampledCar {
                        is_team_0: player.is_team_0,
                        body,
                        boost_amount: player.boost_amount,
                        received_at,
                    },
                );
            }
            if frame.game_state != Some(subtr_actor::GAME_STATE_KICKOFF_COUNTDOWN)
                && frame.live_play != Some(false)
                && frame.game_state != Some(subtr_actor::GAME_STATE_GOAL_SCORED_REPLAY)
                && frame.dt > 0.0
                && let Some(pad_id) = self.boost_pad(player, frame.dt)
            {
                if let Some(edge) = pads
                    .iter_mut()
                    .find(|e| e.pad_id == pad_id && e.kind == LiveBoostPadEventKind::PickedUp)
                {
                    if edge.player.is_none() {
                        edge.player = Some(id);
                    }
                } else {
                    pads.push(LiveBoostPadEvent {
                        timing: Default::default(),
                        pad_id,
                        kind: LiveBoostPadEventKind::PickedUp,
                        sequence: 0,
                        player: Some(id),
                    });
                }
            }
        }
        if frame.game_state != Some(subtr_actor::GAME_STATE_GOAL_SCORED_REPLAY)
            && frame.ball.is_some()
        {
            self.estimate_pad_crossings(frame, &mut pads, &mut next);
        }
        for mut pad in pads {
            if pad.kind == LiveBoostPadEventKind::PickedUp {
                if next.recent_pads.contains_key(&pad.pad_id) {
                    continue;
                }
                next.recent_pads.insert(pad.pad_id.clone(), frame.time);
                if let Some(states) = next.pad_samples.as_mut()
                    && let Ok(id @ 1..=PAD_COUNT) = pad.pad_id.parse::<usize>()
                {
                    let big = standard_soccar_boost_pad_layout()[id - 1].1
                        == subtr_actor::BoostPadSize::Big;
                    states[id - 1].ready_at = frame.time + if big { 10.0 } else { 4.0 };
                }
                next.pickup_sequence = next.pickup_sequence.wrapping_add(1);
                pad.sequence = next.pickup_sequence;
            } else {
                next.recent_pads.remove(&pad.pad_id);
            }
            frame.events.boost_pad_events.push(pad);
        }
        if let Some(scoring_team_is_team_0) = scoring_team {
            frame.events.goals.push(LiveGoalEvent {
                timing: LiveEventTiming::default(),
                scoring_team_is_team_0,
                player: (scorers.len() == 1).then(|| scorers.remove(0)),
                team_zero_score: frame.team_zero_score,
                team_one_score: frame.team_one_score,
            });
        }
        next
    }
}

pub(crate) fn discard_uninitialized_replicas(frame: &mut LiveFrame, local: u32) {
    // During a round reset the SDK can expose new actors at the default pose
    // for several ticks before their first rigid-body update arrives.
    fn initialized(body: &RigidBody) -> bool {
        let q = body.rotation;
        let moving = |v: Option<Vector3f>| v.is_some_and(|v| vec_to_glam(&v) != glam::Vec3::ZERO);
        vec_to_glam(&body.location) != glam::Vec3::ZERO
            || [q.x, q.y, q.z, q.w] != [0.0, 0.0, 0.0, 1.0]
            || moving(body.linear_velocity)
            || moving(body.angular_velocity)
    }

    frame.ball = frame.ball.filter(initialized);
    for player in &mut frame.players {
        if player.player_index != local {
            player.rigid_body = player.rigid_body.filter(initialized);
        }
    }
}

#[cfg(test)]
#[path = "client_sampling_tests.rs"]
mod tests;
