mod contact;
mod physics;

use crate::util::hash::{HashMap, HashSet};
use std::collections::VecDeque;

use super::touch_state::{cmp_player_sort_key, player_sort_key};
use super::*;
use contact::{
    broadphase_could_contact, estimate_smooth_ground_accel, pre_contact_approaches,
    rigid_body_velocity, select_pre_contact_pair, swept_car_hitbox_contact,
};
use physics::evaluate_pending_bump;

const BUMP_MAX_SAMPLE_DT: f32 = 0.18;
const BUMP_HISTORY_WINDOW_SECONDS: f32 = 0.28;
const BUMP_CONTACT_TRIGGER_GAP: f32 = 26.0;
const BUMP_MAX_CONTACT_GAP: f32 = 26.0;
const BUMP_ONE_SIDED_MAX_CONTACT_GAP: f32 = 18.0;
const BUMP_CONTACT_GAP_SAMPLES: usize = 8;
const BUMP_CONFIRMATION_WINDOW_SECONDS: f32 = 0.105;
const BUMP_CONFLICT_HOLD_EXTENSION_SECONDS: f32 = 0.06;
const BUMP_IMPULSE_MEASURE_WINDOW_SECONDS: f32 = 0.115;
const BUMP_REPEAT_COOLDOWN_SECONDS: f32 = 0.45;
const BUMP_SHARED_PLAYER_CLAIM_WINDOW_SECONDS: f32 = 0.16;
const BUMP_DEMO_SUPPRESSION_WINDOW_SECONDS: f32 = 0.65;
const BUMP_FIFTY_FIFTY_SUPPRESSION_WINDOW_SECONDS: f32 = 0.35;
const BUMP_APPROACH_LOOKBACK_SECONDS: f32 = 0.1;
const BUMP_APPROACH_SEPARATION_GAP: f32 = 100.0;

const CAR_GRAVITY_Z: f32 = -650.0;
const CAR_GROUNDED_MAX_Z: f32 = 28.0;
const CAR_FLOOR_LANDING_MAX_Z: f32 = 34.0;
const CAR_MAX_SMOOTH_GROUND_ACCEL: f32 = 4200.0;
const BALL_CONFOUNDER_MAX_DISTANCE: f32 = 190.0;
const SUPERSONIC_SPEED_THRESHOLD: f32 = 2150.0;

// Physics detection thresholds.
const BUMP_MIN_VICTIM_IMPULSE: f32 = 240.0;
const BUMP_GROUNDED_FLAT_MIN_VICTIM_IMPULSE: f32 = 300.0;
const BUMP_MUTUAL_MIN_SEPARATION_IMPULSE: f32 = 340.0;
const BUMP_MUTUAL_OPPOSING_MIN_SEPARATION_IMPULSE: f32 = 260.0;
const BUMP_MUTUAL_MIN_SMALLER_IMPULSE: f32 = 120.0;
const BUMP_MUTUAL_MIN_LARGER_IMPULSE: f32 = 300.0;
const BUMP_MUTUAL_MIN_APPROACH_CLOSING: f32 = -100.0;
const BUMP_MUTUAL_MIN_REL_SPEED: f32 = 250.0;
const BUMP_SHARED_CLAIM_MIN_OTHER_IMPULSE: f32 = 320.0;

const BUMP_ONE_SIDED_MIN_VICTIM_IMPULSE_MAG: f32 = 420.0;
const BUMP_ONE_SIDED_MIN_VICTIM_PUSH: f32 = 280.0;
const BUMP_ONE_SIDED_POP_MIN_VICTIM_PUSH: f32 = 180.0;
const BUMP_ONE_SIDED_POP_MIN_Z: f32 = 180.0;
const BUMP_ONE_SIDED_MIN_CLOSING_SPEED: f32 = 260.0;
const BUMP_ONE_SIDED_MIN_INITIATOR_APPROACH: f32 = 200.0;

/// A player-on-player bump with attacker/victim and impact context.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct BumpEvent {
    /// Physical contact timestamp (seconds), refined via swept hitbox contact.
    pub time: f32,
    /// Replay frame at physical contact.
    pub frame: usize,
    /// Replay timestamp (seconds) when the bump was confirmed and committed.
    pub resolved_time: f32,
    /// Replay frame when the bump was confirmed and committed.
    pub resolved_frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub initiator: PlayerId,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub victim: PlayerId,
    pub initiator_is_team_0: bool,
    pub victim_is_team_0: bool,
    pub is_team_bump: bool,
    pub strength: f32,
    pub confidence: f32,
    pub contact_distance: f32,
    pub closing_speed: f32,
    pub victim_impulse: f32,
    pub initiator_position: [f32; 3],
    pub victim_position: [f32; 3],
}

/// Canonical order-independent key for a pair of players (`a <= b` under
/// [`player_sort_key`]) so deduplication and tie-breaking are deterministic and
/// invariant to input player slice order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct UnorderedPlayerPair {
    a: PlayerId,
    b: PlayerId,
}

impl UnorderedPlayerPair {
    fn new(left: PlayerId, right: PlayerId) -> Self {
        if cmp_player_sort_key(&left, &right) != std::cmp::Ordering::Greater {
            Self { a: left, b: right }
        } else {
            Self { a: right, b: left }
        }
    }

    fn sort_key(&self) -> ((u8, u64, String), (u8, u64, String)) {
        (player_sort_key(&self.a), player_sort_key(&self.b))
    }
}

#[derive(Debug, Clone)]
pub(super) struct PlayerHistorySample {
    pub(super) time: f32,
    pub(super) rigid_body: boxcars::RigidBody,
    pub(super) hitbox: CarHitbox,
    pub(super) dodge_active: bool,
    pub(super) had_ball_touch: bool,
    pub(super) ball_distance: Option<f32>,
}

#[derive(Debug, Clone)]
pub(super) struct ContactPostSample {
    pub(super) time: f32,
    pub(super) body_a: boxcars::RigidBody,
    pub(super) body_b: boxcars::RigidBody,
}

#[derive(Debug, Clone)]
pub(super) struct PendingBumpContact {
    pub(super) player_a: PlayerId,
    pub(super) player_b: PlayerId,
    pub(super) is_team_0_a: bool,
    pub(super) is_team_0_b: bool,
    pub(super) hitbox_a: CarHitbox,
    pub(super) hitbox_b: CarHitbox,
    pub(super) opened_time: f32,
    pub(super) open_dt: f32,
    pub(super) contact_time: f32,
    pub(super) contact_frame: usize,
    pub(super) min_contact_gap: f32,
    pub(super) contact_normal_a_to_b: glam::Vec3,
    pub(super) contact_pos_a: glam::Vec3,
    pub(super) contact_pos_b: glam::Vec3,
    pub(super) contact_point_a: glam::Vec3,
    pub(super) contact_point_b: glam::Vec3,
    pub(super) contact_body_a: boxcars::RigidBody,
    pub(super) contact_body_b: boxcars::RigidBody,
    pub(super) pre_time: f32,
    pub(super) pre_body_a: boxcars::RigidBody,
    pub(super) pre_body_b: boxcars::RigidBody,
    pub(super) pre_dodge_a: bool,
    pub(super) pre_dodge_b: bool,
    pub(super) pre_smooth_accel_a: glam::Vec3,
    pub(super) pre_smooth_accel_b: glam::Vec3,
    /// Pre-contact approach of each car toward the other along the horizontal
    /// centre-to-centre direction.
    pub(super) pre_contact_approaches: Option<(f32, f32)>,
    pub(super) dodge_started_a: bool,
    pub(super) dodge_started_b: bool,
    pub(super) ball_confounder_a: bool,
    pub(super) ball_confounder_b: bool,
    pub(super) suppressed_by_fifty_fifty: bool,
    pub(super) suppressed_by_demo: bool,
    /// Set while either car is missing a rigid body after contact; cleared if
    /// both cars reappear cleanly before finalization.
    pub(super) missing_body_since: Option<f32>,
    pub(super) post_samples: Vec<ContactPostSample>,
}

#[derive(Debug, Clone)]
pub(super) struct EvaluatedBumpCandidate {
    pub(super) event: BumpEvent,
    pub(super) initiator_push_away: f32,
    pub(super) initiator_ball_confounder: bool,
    pub(super) quality_score: f32,
}

/// Detects player-on-player bumps from player frame state, ball proximity, and
/// game events using 3D swept hitbox contact and synchronized multi-frame
/// impulse physics.
#[derive(Debug, Clone, Default)]
pub struct BumpCalculator {
    events: EventStream<BumpEvent>,
    player_history: HashMap<PlayerId, VecDeque<PlayerHistorySample>>,
    pending_contacts: HashMap<UnorderedPlayerPair, PendingBumpContact>,
    last_emitted_pair_time: HashMap<UnorderedPlayerPair, f32>,
    last_player_collision_claim_time: HashMap<PlayerId, f32>,
    recent_demo_pairs: HashMap<UnorderedPlayerPair, f32>,
    last_frame: Option<(usize, f32)>,
    observed_centirad_scale: bool,
    arena: ArenaGeometry,
}

impl BumpCalculator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_arena_geometry(&mut self, arena: ArenaGeometry) {
        self.arena = arena;
    }

    pub fn events(&self) -> &[BumpEvent] {
        self.events.all()
    }

    pub(crate) fn events_changed(&self) -> bool {
        self.events.changed()
    }

    pub fn new_events(&self) -> &[BumpEvent] {
        self.events.new_events()
    }

    pub fn update(
        &mut self,
        frame: &FrameInfo,
        players: &PlayerFrameState,
        events: &FrameEventsState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.update_with_context(
            frame,
            &BallFrameState::Missing,
            players,
            events,
            &FiftyFiftyState::default(),
            live_play_state,
        )
    }

    pub fn update_with_fifty_fifty_state(
        &mut self,
        frame: &FrameInfo,
        players: &PlayerFrameState,
        events: &FrameEventsState,
        fifty_fifty_state: &FiftyFiftyState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.update_with_context(
            frame,
            &BallFrameState::Missing,
            players,
            events,
            fifty_fifty_state,
            live_play_state,
        )
    }

    pub fn update_with_context(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        events: &FrameEventsState,
        fifty_fifty_state: &FiftyFiftyState,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        let previous_frame = self.last_frame.replace((frame.frame_number, frame.time));
        self.detect_angular_velocity_scale(players);
        self.record_demo_pairs(frame, events);

        if !live_play_state.is_live_play {
            // Flush any pending contacts that already gathered post-impact data
            // before live play ended (e.g., a bump immediately preceding a goal).
            self.flush_pending_contacts(frame.frame_number, frame.time, Some(fifty_fifty_state));
            self.player_history.clear();
            self.pending_contacts.clear();
            self.prune_expired_state(frame.time);
            return Ok(());
        }

        let valid_dt = frame.dt > 0.0 && frame.dt <= BUMP_MAX_SAMPLE_DT;
        if !valid_dt {
            // A sampling gap closes the confirmation window: judge pending
            // contacts on the post-contact samples gathered before it.
            if let Some((previous_frame, previous_time)) = previous_frame {
                self.flush_pending_contacts(previous_frame, previous_time, Some(fifty_fifty_state));
            }
            self.player_history.clear();
        }

        let ball_pos = ball.position();
        if valid_dt {
            self.update_existing_pending_contacts(
                frame,
                ball_pos,
                players,
                events,
                fifty_fifty_state,
            );
            self.scan_new_contacts(frame, ball_pos, players, events, fifty_fifty_state);
            self.finalize_ready_contacts(frame, fifty_fifty_state);
        }

        self.push_player_history(frame, ball_pos, players, events);
        self.prune_expired_state(frame.time);

        Ok(())
    }

    /// Evaluates and commits any pending contacts still awaiting their
    /// confirmation window at end of stream, matching the non-live-play flush
    /// behavior so replays ending immediately after a bump do not lose it.
    pub fn finish(&mut self) {
        self.events.begin_update();
        if let Some((frame_number, time)) = self.last_frame {
            self.flush_pending_contacts(frame_number, time, None);
        }
        self.player_history.clear();
        self.pending_contacts.clear();
    }

    fn detect_angular_velocity_scale(&mut self, players: &PlayerFrameState) {
        if self.observed_centirad_scale {
            return;
        }
        for player in &players.players {
            if let Some(rb) = player.rigid_body.as_ref()
                && let Some(raw_w) = rb.angular_velocity.as_ref()
                && vec_to_glam(raw_w).length() > 10.0
            {
                self.observed_centirad_scale = true;
                return;
            }
        }
    }

    fn record_demo_pairs(&mut self, frame: &FrameInfo, events: &FrameEventsState) {
        for demo in &events.demo_events {
            let key = UnorderedPlayerPair::new(demo.attacker.clone(), demo.victim.clone());
            self.recent_demo_pairs.insert(key, frame.time);
        }
        for demo in &events.active_demos {
            let key = UnorderedPlayerPair::new(demo.attacker.clone(), demo.victim.clone());
            self.recent_demo_pairs.insert(key, frame.time);
        }
    }

    fn prune_expired_state(&mut self, current_time: f32) {
        self.recent_demo_pairs.retain(|_, demo_time| {
            current_time - *demo_time <= BUMP_DEMO_SUPPRESSION_WINDOW_SECONDS
        });
        self.last_emitted_pair_time
            .retain(|_, emitted_time| current_time - *emitted_time < BUMP_REPEAT_COOLDOWN_SECONDS);
        self.last_player_collision_claim_time
            .retain(|_, claim_time| {
                current_time - *claim_time <= BUMP_SHARED_PLAYER_CLAIM_WINDOW_SECONDS
            });
    }

    fn is_recent_demo_pair(&self, current_time: f32, left: &PlayerId, right: &PlayerId) -> bool {
        if self.recent_demo_pairs.is_empty() {
            return false;
        }
        let key = UnorderedPlayerPair::new(left.clone(), right.clone());
        self.recent_demo_pairs.get(&key).is_some_and(|demo_time| {
            (current_time - *demo_time).abs() <= BUMP_DEMO_SUPPRESSION_WINDOW_SECONDS
        })
    }

    fn is_recent_demo_pair_key(&self, current_time: f32, key: &UnorderedPlayerPair) -> bool {
        self.recent_demo_pairs.get(key).is_some_and(|demo_time| {
            (current_time - *demo_time).abs() <= BUMP_DEMO_SUPPRESSION_WINDOW_SECONDS
        })
    }

    fn is_on_cooldown(&self, current_time: f32, left: &PlayerId, right: &PlayerId) -> bool {
        if self.last_emitted_pair_time.is_empty() {
            return false;
        }
        let key = UnorderedPlayerPair::new(left.clone(), right.clone());
        self.is_on_cooldown_key(current_time, &key)
    }

    fn is_on_cooldown_key(&self, current_time: f32, key: &UnorderedPlayerPair) -> bool {
        self.last_emitted_pair_time
            .get(key)
            .is_some_and(|last_time| current_time - *last_time < BUMP_REPEAT_COOLDOWN_SECONDS)
    }

    fn has_recent_player_collision_claim(&self, current_time: f32, player: &PlayerId) -> bool {
        self.last_player_collision_claim_time
            .get(player)
            .is_some_and(|last_time| {
                current_time - *last_time <= BUMP_SHARED_PLAYER_CLAIM_WINDOW_SECONDS
            })
    }

    fn push_player_history(
        &mut self,
        frame: &FrameInfo,
        ball_pos: Option<glam::Vec3>,
        players: &PlayerFrameState,
        events: &FrameEventsState,
    ) {
        let mut active_count = 0usize;
        for player in &players.players {
            let Some(rigid_body) = player.rigid_body else {
                continue;
            };
            active_count += 1;
            let had_ball_touch = events
                .touch_events
                .iter()
                .any(|touch| touch.player.as_ref() == Some(&player.player_id));
            let ball_distance =
                ball_pos.map(|bp| (bp - vec_to_glam(&rigid_body.location)).length());
            let history = if let Some(history) = self.player_history.get_mut(&player.player_id) {
                history
            } else {
                self.player_history
                    .entry(player.player_id.clone())
                    .or_default()
            };
            history.push_back(PlayerHistorySample {
                time: frame.time,
                rigid_body,
                hitbox: player.hitbox,
                dodge_active: player.dodge_active,
                had_ball_touch,
                ball_distance,
            });
            while history
                .front()
                .is_some_and(|oldest| frame.time - oldest.time > BUMP_HISTORY_WINDOW_SECONDS)
            {
                history.pop_front();
            }
        }
        // Drop history for players whose car disappeared (e.g. demolished) so we
        // don't interpolate across a respawn teleport.
        if self.player_history.len() > active_count {
            self.player_history.retain(|player_id, _| {
                players
                    .players
                    .iter()
                    .any(|p| p.rigid_body.is_some() && &p.player_id == player_id)
            });
        }
    }

    fn update_existing_pending_contacts(
        &mut self,
        frame: &FrameInfo,
        ball_pos: Option<glam::Vec3>,
        players: &PlayerFrameState,
        events: &FrameEventsState,
        fifty_fifty_state: &FiftyFiftyState,
    ) {
        if self.pending_contacts.is_empty() {
            return;
        }
        let mut keys: Vec<UnorderedPlayerPair> = self.pending_contacts.keys().cloned().collect();
        keys.sort_by_key(UnorderedPlayerPair::sort_key);

        for key in keys {
            let Some(mut pending) = self.pending_contacts.remove(&key) else {
                continue;
            };

            if self.is_recent_demo_pair(frame.time, &pending.player_a, &pending.player_b) {
                // Confirmed demolition suppresses this pending contact.
                continue;
            }
            if Self::is_recent_fifty_fifty_pair(
                frame.time,
                fifty_fifty_state,
                &pending.player_a,
                &pending.player_b,
            ) {
                pending.suppressed_by_fifty_fifty = true;
            }

            let sample_a = players.player(&pending.player_a);
            let sample_b = players.player(&pending.player_b);
            let bodies = match (sample_a, sample_b) {
                (Some(sa), Some(sb)) => match (sa.rigid_body, sb.rigid_body) {
                    (Some(body_a), Some(body_b)) => Some((sa, body_a, sb, body_b)),
                    _ => None,
                },
                _ => None,
            };

            let Some((sa, body_a, sb, body_b)) = bodies else {
                // Explicitly distinguish temporary absence from confirmed/unattributed
                // demolition: keep the pending contact alive until the window ends so
                // either a delayed demo event arrives or a briefly sleeping car returns.
                pending.missing_body_since.get_or_insert(frame.time);
                let speed_a = rigid_body_velocity(&pending.pre_body_a).length();
                let speed_b = rigid_body_velocity(&pending.pre_body_b).length();
                if speed_a >= SUPERSONIC_SPEED_THRESHOLD || speed_b >= SUPERSONIC_SPEED_THRESHOLD {
                    pending.suppressed_by_demo = true;
                }
                self.pending_contacts.insert(key, pending);
                continue;
            };

            // Both cars are present again; any prior single-frame missing body was temporary.
            pending.missing_body_since = None;

            // Track dodge initiation & ball contact during the collision window.
            let prev_dodge_a = self
                .player_history
                .get(&pending.player_a)
                .and_then(|h| h.back())
                .is_some_and(|s| s.dodge_active);
            let prev_dodge_b = self
                .player_history
                .get(&pending.player_b)
                .and_then(|h| h.back())
                .is_some_and(|s| s.dodge_active);
            if !pending.pre_dodge_a && !prev_dodge_a && sa.dodge_active {
                pending.dodge_started_a = true;
            }
            if !pending.pre_dodge_b && !prev_dodge_b && sb.dodge_active {
                pending.dodge_started_b = true;
            }
            if Self::has_ball_confounder(&pending.player_a, &body_a, ball_pos, events) {
                pending.ball_confounder_a = true;
            }
            if Self::has_ball_confounder(&pending.player_b, &body_b, ball_pos, events) {
                pending.ball_confounder_b = true;
            }

            // Refine minimum contact gap only when the new sample is genuinely tighter
            // so prolonged overlap (`gap <= 1.0`) keeps the earliest physical contact
            // timestamp rather than drifting forward.
            if let (Some(prev_a), Some(prev_b)) = (
                self.player_history
                    .get(&pending.player_a)
                    .and_then(|h| h.back()),
                self.player_history
                    .get(&pending.player_b)
                    .and_then(|h| h.back()),
            ) && pending.min_contact_gap > 0.5
                && broadphase_could_contact(
                    &prev_a.rigid_body,
                    &body_a,
                    sa.hitbox,
                    &prev_b.rigid_body,
                    &body_b,
                    sb.hitbox,
                    frame.dt,
                    pending.min_contact_gap - 0.5,
                )
                && let Some(swept) = swept_car_hitbox_contact(
                    &prev_a.rigid_body,
                    &body_a,
                    sa.hitbox,
                    &prev_b.rigid_body,
                    &body_b,
                    sb.hitbox,
                    frame.time - frame.dt,
                    frame.dt,
                )
                && swept.min_gap + 0.5 < pending.min_contact_gap
            {
                pending.min_contact_gap = swept.min_gap;
                pending.contact_time = swept.contact_time;
                pending.contact_frame = frame.frame_number;
                pending.contact_normal_a_to_b = swept.normal_a_to_b;
                pending.contact_pos_a = swept.pos_a;
                pending.contact_pos_b = swept.pos_b;
                pending.contact_point_a = swept.contact_point_a;
                pending.contact_point_b = swept.contact_point_b;
                pending.contact_body_a = swept.contact_body_a;
                pending.contact_body_b = swept.contact_body_b;
            }

            pending.post_samples.push(ContactPostSample {
                time: frame.time,
                body_a,
                body_b,
            });

            self.pending_contacts.insert(key, pending);
        }
    }

    fn scan_new_contacts(
        &mut self,
        frame: &FrameInfo,
        ball_pos: Option<glam::Vec3>,
        players: &PlayerFrameState,
        events: &FrameEventsState,
        fifty_fifty_state: &FiftyFiftyState,
    ) {
        let current_players: Vec<_> = players
            .players
            .iter()
            .filter_map(|player| {
                let body = player.rigid_body?;
                let history = self.player_history.get(&player.player_id)?;
                let prev = history.back()?;
                Some((player, body, prev, history))
            })
            .collect();

        for i in 0..current_players.len() {
            for j in (i + 1)..current_players.len() {
                let (p0, body_0, prev_0, hist_0) = current_players[i];
                let (p1, body_1, prev_1, hist_1) = current_players[j];

                // Fast broadphase bounding check BEFORE cloning/hashing `PlayerId`s
                // or doing OBB swept distance.
                if !broadphase_could_contact(
                    &prev_0.rigid_body,
                    &body_0,
                    p0.hitbox,
                    &prev_1.rigid_body,
                    &body_1,
                    p1.hitbox,
                    frame.dt,
                    BUMP_CONTACT_TRIGGER_GAP,
                ) {
                    continue;
                }

                // Canonicalize `(A, B)` order so internal pair representation and
                // tie-breaking never depend on input player ordering.
                let (pa, body_a, prev_a, hist_a, pb, body_b, prev_b, hist_b) =
                    if cmp_player_sort_key(&p0.player_id, &p1.player_id)
                        != std::cmp::Ordering::Greater
                    {
                        (p0, body_0, prev_0, hist_0, p1, body_1, prev_1, hist_1)
                    } else {
                        (p1, body_1, prev_1, hist_1, p0, body_0, prev_0, hist_0)
                    };

                let pair_key = UnorderedPlayerPair {
                    a: pa.player_id.clone(),
                    b: pb.player_id.clone(),
                };
                if self.pending_contacts.contains_key(&pair_key)
                    || self.is_on_cooldown_key(frame.time, &pair_key)
                    || self.is_recent_demo_pair_key(frame.time, &pair_key)
                {
                    continue;
                }

                let Some(swept) = swept_car_hitbox_contact(
                    &prev_a.rigid_body,
                    &body_a,
                    pa.hitbox,
                    &prev_b.rigid_body,
                    &body_b,
                    pb.hitbox,
                    frame.time - frame.dt,
                    frame.dt,
                ) else {
                    continue;
                };

                if swept.min_gap > BUMP_CONTACT_TRIGGER_GAP {
                    continue;
                }

                let (pre_a, pre_b, stepped_back) = select_pre_contact_pair(hist_a, hist_b);
                let pre_smooth_accel_a = estimate_smooth_ground_accel(hist_a, pre_a.time);
                let pre_smooth_accel_b = estimate_smooth_ground_accel(hist_b, pre_b.time);

                let normal_a_to_b = contact::orient_contact_normal(
                    swept.normal_a_to_b,
                    vec_to_glam(&pre_a.rigid_body.location),
                    vec_to_glam(&pre_b.rigid_body.location),
                    swept.pos_a,
                    swept.pos_b,
                )
                .unwrap_or(swept.normal_a_to_b);

                let centre_a_to_b = vec_to_glam(&body_b.location) - vec_to_glam(&body_a.location);
                let pre_contact_approaches = glam::Vec3::new(centre_a_to_b.x, centre_a_to_b.y, 0.0)
                    .try_normalize()
                    .and_then(|normal| pre_contact_approaches(hist_a, hist_b, normal));

                let dodge_started_a = (!pre_a.dodge_active && prev_a.dodge_active)
                    || (!pre_a.dodge_active && pa.dodge_active);
                let dodge_started_b = (!pre_b.dodge_active && prev_b.dodge_active)
                    || (!pre_b.dodge_active && pb.dodge_active);
                let ball_confounder_a = pre_a.had_ball_touch
                    || prev_a.had_ball_touch
                    || pre_a
                        .ball_distance
                        .is_some_and(|d| d <= BALL_CONFOUNDER_MAX_DISTANCE)
                    || prev_a
                        .ball_distance
                        .is_some_and(|d| d <= BALL_CONFOUNDER_MAX_DISTANCE)
                    || Self::has_ball_confounder(&pa.player_id, &body_a, ball_pos, events);
                let ball_confounder_b = pre_b.had_ball_touch
                    || prev_b.had_ball_touch
                    || pre_b
                        .ball_distance
                        .is_some_and(|d| d <= BALL_CONFOUNDER_MAX_DISTANCE)
                    || prev_b
                        .ball_distance
                        .is_some_and(|d| d <= BALL_CONFOUNDER_MAX_DISTANCE)
                    || Self::has_ball_confounder(&pb.player_id, &body_b, ball_pos, events);
                let suppressed_by_fifty_fifty = Self::is_recent_fifty_fifty_pair(
                    frame.time,
                    fifty_fifty_state,
                    &pa.player_id,
                    &pb.player_id,
                );

                let mut post_samples = Vec::with_capacity(4);
                if stepped_back {
                    post_samples.push(ContactPostSample {
                        time: prev_a.time.max(prev_b.time),
                        body_a: prev_a.rigid_body,
                        body_b: prev_b.rigid_body,
                    });
                }
                post_samples.push(ContactPostSample {
                    time: frame.time,
                    body_a,
                    body_b,
                });

                self.pending_contacts.insert(
                    pair_key,
                    PendingBumpContact {
                        player_a: pa.player_id.clone(),
                        player_b: pb.player_id.clone(),
                        is_team_0_a: pa.is_team_0,
                        is_team_0_b: pb.is_team_0,
                        hitbox_a: pa.hitbox,
                        hitbox_b: pb.hitbox,
                        opened_time: frame.time,
                        open_dt: frame.dt,
                        contact_time: swept.contact_time,
                        contact_frame: frame.frame_number,
                        min_contact_gap: swept.min_gap,
                        contact_normal_a_to_b: normal_a_to_b,
                        contact_pos_a: swept.pos_a,
                        contact_pos_b: swept.pos_b,
                        contact_point_a: swept.contact_point_a,
                        contact_point_b: swept.contact_point_b,
                        contact_body_a: swept.contact_body_a,
                        contact_body_b: swept.contact_body_b,
                        pre_time: pre_a.time.min(pre_b.time),
                        pre_body_a: pre_a.rigid_body,
                        pre_body_b: pre_b.rigid_body,
                        pre_dodge_a: pre_a.dodge_active,
                        pre_dodge_b: pre_b.dodge_active,
                        pre_smooth_accel_a,
                        pre_smooth_accel_b,
                        pre_contact_approaches,
                        dodge_started_a,
                        dodge_started_b,
                        ball_confounder_a,
                        ball_confounder_b,
                        suppressed_by_fifty_fifty,
                        suppressed_by_demo: false,
                        missing_body_since: None,
                        post_samples,
                    },
                );
            }
        }
    }

    fn finalize_ready_contacts(&mut self, frame: &FrameInfo, fifty_fifty_state: &FiftyFiftyState) {
        if self.pending_contacts.is_empty() {
            return;
        }

        // Partition pending contacts into connected components over shared
        // players so multi-car chains (e.g. A-B, B-C, C-D) arbitrate together
        // rather than finalizing one edge prematurely.
        let mut keys: Vec<UnorderedPlayerPair> = self.pending_contacts.keys().cloned().collect();
        keys.sort_by_key(UnorderedPlayerPair::sort_key);

        let mut visited = vec![false; keys.len()];
        let mut ready_keys = Vec::new();
        let max_hold_window =
            BUMP_CONFIRMATION_WINDOW_SECONDS + BUMP_CONFLICT_HOLD_EXTENSION_SECONDS;

        for start in 0..keys.len() {
            if visited[start] {
                continue;
            }
            let mut component_indices = Vec::new();
            let mut stack = vec![start];
            visited[start] = true;
            let mut component_players: HashSet<PlayerId> = HashSet::default();

            while let Some(idx) = stack.pop() {
                component_indices.push(idx);
                component_players.insert(keys[idx].a.clone());
                component_players.insert(keys[idx].b.clone());
                for next in 0..keys.len() {
                    if !visited[next]
                        && (component_players.contains(&keys[next].a)
                            || component_players.contains(&keys[next].b))
                    {
                        visited[next] = true;
                        stack.push(next);
                    }
                }
            }

            // Require genuine elapsed time since opening (no `frame.dt >= window`
            // shortcut) so coarse-dt (e.g. 10 Hz) inputs always allow the next
            // sample to deliver a delayed demolition or delayed velocity update.
            let mut any_base_ready = false;
            let mut all_base_ready = true;
            let mut any_hit_hold_deadline = false;
            for &idx in &component_indices {
                let pending = &self.pending_contacts[&keys[idx]];
                let elapsed = frame.time - pending.opened_time;
                if elapsed >= BUMP_CONFIRMATION_WINDOW_SECONDS {
                    any_base_ready = true;
                    if elapsed >= max_hold_window {
                        any_hit_hold_deadline = true;
                    }
                } else {
                    all_base_ready = false;
                }
            }

            if !any_base_ready {
                continue;
            }

            if all_base_ready || any_hit_hold_deadline {
                for &idx in &component_indices {
                    let pending = &self.pending_contacts[&keys[idx]];
                    if frame.time - pending.opened_time >= BUMP_CONFIRMATION_WINDOW_SECONDS {
                        ready_keys.push(keys[idx].clone());
                    }
                }
            }
        }

        if ready_keys.is_empty() {
            return;
        }

        let mut ready_pending = Vec::with_capacity(ready_keys.len());
        for key in ready_keys {
            if let Some(pending) = self.pending_contacts.remove(&key) {
                ready_pending.push(pending);
            }
        }
        self.evaluate_and_emit_batch(
            frame.frame_number,
            frame.time,
            ready_pending,
            Some(fifty_fifty_state),
        );
    }

    fn flush_pending_contacts(
        &mut self,
        resolved_frame: usize,
        resolved_time: f32,
        fifty_fifty_state: Option<&FiftyFiftyState>,
    ) {
        let mut entries: Vec<(UnorderedPlayerPair, PendingBumpContact)> =
            self.pending_contacts.drain().collect();
        entries.sort_by_key(|(key, _)| key.sort_key());
        let pending_list = entries.into_iter().map(|(_, p)| p).collect();
        self.evaluate_and_emit_batch(
            resolved_frame,
            resolved_time,
            pending_list,
            fifty_fifty_state,
        );
    }

    fn evaluate_and_emit_batch(
        &mut self,
        resolved_frame: usize,
        resolved_time: f32,
        pending_batch: Vec<PendingBumpContact>,
        fifty_fifty_state: Option<&FiftyFiftyState>,
    ) {
        let centirad_scale = self.observed_centirad_scale;
        let mut candidates: Vec<EvaluatedBumpCandidate> = pending_batch
            .into_iter()
            .filter(|pending| {
                // If a car vanished shortly after contact and never returned
                // before finalization, suppress as an unattributed demolition.
                let vanished_near_contact = pending
                    .missing_body_since
                    .is_some_and(|t| t - pending.opened_time <= 0.12);
                !pending.suppressed_by_demo
                    && !vanished_near_contact
                    && !pending.suppressed_by_fifty_fifty
                    && !self.is_recent_demo_pair(
                        resolved_time,
                        &pending.player_a,
                        &pending.player_b,
                    )
                    && !fifty_fifty_state.is_some_and(|ff| {
                        Self::is_recent_fifty_fifty_pair(
                            resolved_time,
                            ff,
                            &pending.player_a,
                            &pending.player_b,
                        )
                    })
                    && !self.is_on_cooldown(resolved_time, &pending.player_a, &pending.player_b)
            })
            .filter_map(|pending| {
                evaluate_pending_bump(
                    &self.arena,
                    resolved_frame,
                    resolved_time,
                    &pending,
                    centirad_scale,
                )
            })
            .collect();

        // Deterministic total order: strongest physical collision first, then
        // contact frame/time, then canonical `(initiator, victim)` player keys.
        candidates.sort_by(|left, right| {
            right
                .quality_score
                .total_cmp(&left.quality_score)
                .then_with(|| left.event.frame.cmp(&right.event.frame))
                .then_with(|| left.event.time.total_cmp(&right.event.time))
                .then_with(|| {
                    player_sort_key(&left.event.initiator)
                        .cmp(&player_sort_key(&right.event.initiator))
                })
                .then_with(|| {
                    player_sort_key(&left.event.victim).cmp(&player_sort_key(&right.event.victim))
                })
        });

        for candidate in candidates {
            let event = candidate.event;
            if self.is_on_cooldown(resolved_time, &event.initiator, &event.victim) {
                continue;
            }
            if self.has_recent_player_collision_claim(resolved_time, &event.victim)
                && (candidate.initiator_ball_confounder
                    || candidate.initiator_push_away < BUMP_SHARED_CLAIM_MIN_OTHER_IMPULSE)
            {
                continue;
            }

            let key = UnorderedPlayerPair::new(event.initiator.clone(), event.victim.clone());
            self.last_emitted_pair_time.insert(key, resolved_time);
            self.last_player_collision_claim_time
                .insert(event.initiator.clone(), resolved_time);
            self.last_player_collision_claim_time
                .insert(event.victim.clone(), resolved_time);
            self.events.push(event);
        }
    }

    fn has_ball_confounder(
        player_id: &PlayerId,
        body: &boxcars::RigidBody,
        ball_pos: Option<glam::Vec3>,
        events: &FrameEventsState,
    ) -> bool {
        if events
            .touch_events
            .iter()
            .any(|touch| touch.player.as_ref() == Some(player_id))
        {
            return true;
        }
        ball_pos.is_some_and(|bp| {
            (bp - vec_to_glam(&body.location)).length() <= BALL_CONFOUNDER_MAX_DISTANCE
        })
    }

    fn is_recent_fifty_fifty_pair(
        current_time: f32,
        fifty_fifty_state: &FiftyFiftyState,
        left: &PlayerId,
        right: &PlayerId,
    ) -> bool {
        if fifty_fifty_state
            .active_event
            .as_ref()
            .is_some_and(|event| Self::active_fifty_fifty_matches_pair(event, left, right))
        {
            return true;
        }

        fifty_fifty_state
            .resolved_events
            .iter()
            .any(|event| Self::resolved_fifty_fifty_matches_pair(event, left, right))
            || fifty_fifty_state
                .last_resolved_event
                .as_ref()
                .is_some_and(|event| {
                    current_time - event.resolve_time <= BUMP_FIFTY_FIFTY_SUPPRESSION_WINDOW_SECONDS
                        && Self::resolved_fifty_fifty_matches_pair(event, left, right)
                })
    }

    fn active_fifty_fifty_matches_pair(
        event: &ActiveFiftyFifty,
        left: &PlayerId,
        right: &PlayerId,
    ) -> bool {
        Self::optional_player_pair_matches(
            event.team_zero_player.as_ref(),
            event.team_one_player.as_ref(),
            left,
            right,
        )
    }

    fn resolved_fifty_fifty_matches_pair(
        event: &FiftyFiftyEvent,
        left: &PlayerId,
        right: &PlayerId,
    ) -> bool {
        Self::optional_player_pair_matches(
            event.team_zero_player.as_ref(),
            event.team_one_player.as_ref(),
            left,
            right,
        )
    }

    fn optional_player_pair_matches(
        team_zero_player: Option<&PlayerId>,
        team_one_player: Option<&PlayerId>,
        left: &PlayerId,
        right: &PlayerId,
    ) -> bool {
        matches!(
            (team_zero_player, team_one_player),
            (Some(team_zero_player), Some(team_one_player))
                if (team_zero_player == left && team_one_player == right)
                    || (team_zero_player == right && team_one_player == left)
        )
    }
}

#[cfg(test)]
#[path = "../bump_tests.rs"]
mod tests;
