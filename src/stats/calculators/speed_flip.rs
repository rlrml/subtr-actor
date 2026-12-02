use super::*;

// A speed flip is a ground-initiated forward-diagonal dodge whose pitch
// rotation is rapidly and sustainably cancelled while the un-cancellable roll
// sweeps the car cleanly around its nose-to-tail axis.
//
// Rather than duplicating dodge tracking or gating on post-flip speed gain
// (which rejects legitimate low-speed / boostless speed flips and conflates
// post-flip turns or wall landings with the flip itself), this calculator
// classifies the canonical `DodgeEvent`s emitted by `FlipImpulseCalculator`
// using the unified `DodgePhysics` signature measured over Rocket League's
// 0.65s active dodge-torque window:
//
//   (a) Ground-initiated movement dodge that stays low (not an aerial
//       flip-cancel) and remains airborne long enough to complete the flip
//       (not a wavedash).
//   (b) Forward-diagonal commanded dodge torque (`y > 0` and real `|x|`),
//       excluding pure front flips, near-pure side flips, and backflips.
//   (c) Fast, sustained pitch cancel reconstructed via 120 Hz rigid-body
//       inverse dynamics (`mean_pitch_cancel`, `late_pitch_cancel`,
//       `cancel_duration_seconds`, `cancel_onset_seconds`) plus real
//       divergence from the counterfactual uncancelled rigid-body twin.
//   (d) Clean longitudinal roll recovery (`integrated_roll_degrees`,
//       `roll_axis_dominance`) without the nose snapping skyward
//       (`max_forward_z`).
//
// Inputs that do not replicate `DodgeTorque` (e.g. the BakkesMod live path)
// fall back to model-free body-frame rotation criteria over the same window.

/// Peak car z-height allowed during the active dodge window. Ground speed flips
/// peak around 80-155 uu; aerial takeoffs climb well past this ceiling.
const SPEED_FLIP_MAX_HEIGHT_DURING_DODGE: f32 = 200.0;
/// Minimum airborne duration before touching back down on the floor. Dodges
/// that land sooner are wavedashes / floor hits rather than speed flips.
const SPEED_FLIP_MIN_EARLY_LANDING_SECONDS: f32 = 0.45;
/// Minimum forward-diagonal score (`sin(2 * theta)`) when replicated dodge
/// torque is available. Rejects pure front flips, near-pure side flips, and
/// backflips.
const SPEED_FLIP_MIN_DIAGONAL_SCORE: f32 = 0.40;
/// Minimum time-averaged reconstructed pitch-cancel input over `[0.08s, 0.60s]`.
const SPEED_FLIP_MIN_MEAN_PITCH_CANCEL: f32 = 0.65;
/// Minimum reconstructed pitch-cancel input over the late window
/// `[0.35s, 0.60s]`. Rejects brief dips / early releases that un-cancel.
const SPEED_FLIP_MIN_LATE_PITCH_CANCEL: f32 = 0.45;
/// Minimum total seconds with active reconstructed pitch cancel (`>= 0.60`).
const SPEED_FLIP_MIN_CANCEL_DURATION_SECONDS: f32 = 0.30;
/// Latest elapsed time (seconds) by which the pitch cancel must engage.
const SPEED_FLIP_MAX_CANCEL_ONSET_SECONDS: f32 = 0.25;
/// Minimum signed longitudinal roll (degrees) accumulated in the commanded roll
/// direction during the dodge torque window.
const SPEED_FLIP_MIN_INTEGRATED_ROLL_DEGREES: f32 = 120.0;
/// Minimum time-averaged fraction of angular speed aligned with longitudinal
/// roll during `[0.08s, 0.60s]`.
const SPEED_FLIP_MIN_ROLL_AXIS_DOMINANCE: f32 = 0.78;
/// Minimum peak nose divergence (degrees) from the counterfactual uncancelled
/// rigid-body twin.
const SPEED_FLIP_MIN_TWIN_FORWARD_DIVERGENCE_DEGREES: f32 = 25.0;
/// Minimum normalized preference for the counterfactual cancelled twin over the
/// uncancelled twin (`(unc_err - can_err) / (unc_err + can_err)`).
const SPEED_FLIP_MIN_TWIN_CANCEL_PREFERENCE: f32 = 0.25;
/// Maximum upward nose pitch (`forward.z`) allowed during the active dodge
/// window. Rejects un-cancelled flips whose nose snaps skyward.
const SPEED_FLIP_MAX_FORWARD_Z: f32 = 0.30;

// Model-free angular-axis convergence thresholds when `DodgeTorque` is
// unavailable (e.g. the BakkesMod live path).
const SPEED_FLIP_FALLBACK_MIN_ONSET_PITCH_ANGLE_DEGREES: f32 = 12.0;
const SPEED_FLIP_FALLBACK_MAX_ONSET_PITCH_ANGLE_DEGREES: f32 = 80.0;
const SPEED_FLIP_FALLBACK_MAX_MID_PITCH_ANGLE_DEGREES: f32 = 18.0;
const SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_CONVERGENCE_DEGREES: f32 = 14.0;
const SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_DOMINANCE: f32 = 0.78;
const SPEED_FLIP_FALLBACK_MAX_FORWARD_DEVIATION_DEGREES: f32 = 65.0;

/// During kickoff approach, only dodges this soon after the kickoff start are
/// annotated with a meaningful `time_since_kickoff_start`.
const SPEED_FLIP_MAX_START_AFTER_KICKOFF_SECONDS: f32 = 1.1;
/// Players reaching at least this speed are treated as moving for kickoff-start
/// timing.
const SPEED_FLIP_KICKOFF_MOTION_SPEED: f32 = 100.0;

/// A ground-initiated forward-diagonal dodge whose pitch rotation is rapidly
/// and sustainably cancelled into a clean longitudinal roll (a speed flip).
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SpeedFlipEvent {
    pub time: f32,
    pub frame: usize,
    pub resolved_time: f32,
    pub resolved_frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    pub is_team_0: bool,
    /// Seconds between the kickoff start and this dodge, or 0 when the dodge did
    /// not happen during a kickoff approach.
    pub time_since_kickoff_start: f32,
    pub start_position: [f32; 3],
    pub end_position: [f32; 3],
    pub start_speed: f32,
    pub max_speed: f32,
    /// Peak gain in speed measured along the car's dodge-start heading (uu/s).
    /// Reported as telemetry; not a gate on detection.
    pub forward_speed_gain: f32,
    /// Minimum cosine alignment between the car's horizontal forward and its
    /// horizontal travel direction across the active dodge window.
    pub min_travel_alignment: f32,
    /// Largest angle (degrees) the nose swept from its dodge-start heading
    /// across the active dodge window.
    pub max_forward_deviation_degrees: f32,
    /// Largest angle (degrees) the car's up vector swept from dodge start
    /// across the active dodge window.
    pub roll_sweep_degrees: f32,
    /// Car-local side component of the replicated dodge torque. Its sign is
    /// used to retain left/right kickoff approach direction.
    #[serde(default)]
    pub dodge_side_component: f32,
    pub confidence: f32,
}

fn normalize_speed_flip_score(value: f32, min_value: f32, max_value: f32) -> f32 {
    if max_value <= min_value {
        return 0.0;
    }
    ((value - min_value) / (max_value - min_value)).clamp(0.0, 1.0)
}

/// Evaluates whether a finalized dodge's physics constitute a speed flip and
/// returns its rotational quality confidence in `[0, 1]`.
pub(crate) fn score_speed_flip_from_dodge_physics(
    dodge_torque: Option<[f32; 3]>,
    rotation: Option<&DodgeRotation>,
    physics: &DodgePhysics,
) -> Option<f32> {
    // (a) Must be a ground-initiated movement dodge that stays low and does
    // not land immediately (rejects aerials and wavedashes).
    if !physics.ground_launch {
        return None;
    }
    if physics.max_height_during_dodge > SPEED_FLIP_MAX_HEIGHT_DURING_DODGE {
        return None;
    }
    if physics
        .early_landing_seconds
        .is_some_and(|landing| landing < SPEED_FLIP_MIN_EARLY_LANDING_SECONDS)
    {
        return None;
    }
    if physics.max_forward_z > SPEED_FLIP_MAX_FORWARD_Z {
        return None;
    }

    if let Some([tq_x, tq_y, tq_z]) = dodge_torque {
        // (b) Commanded forward-diagonal dodge torque.
        let torque = glam::Vec3::new(tq_x, tq_y, tq_z);
        let diagonal_score = dodge_forward_diagonal_score(torque);
        if torque.y <= 0.0 || diagonal_score < SPEED_FLIP_MIN_DIAGONAL_SCORE {
            return None;
        }

        // (c) Fast, sustained pitch cancel verified by inverse dynamics and
        // two-sided counterfactual rigid-body twins.
        if physics.mean_pitch_cancel < SPEED_FLIP_MIN_MEAN_PITCH_CANCEL {
            return None;
        }
        if physics.late_pitch_cancel < SPEED_FLIP_MIN_LATE_PITCH_CANCEL {
            return None;
        }
        if physics.cancel_duration_seconds < SPEED_FLIP_MIN_CANCEL_DURATION_SECONDS {
            return None;
        }
        let onset = physics.cancel_onset_seconds?;
        if onset > SPEED_FLIP_MAX_CANCEL_ONSET_SECONDS {
            return None;
        }
        if physics.twin_forward_divergence_degrees < SPEED_FLIP_MIN_TWIN_FORWARD_DIVERGENCE_DEGREES
        {
            return None;
        }
        if physics.twin_cancel_preference < SPEED_FLIP_MIN_TWIN_CANCEL_PREFERENCE {
            return None;
        }

        // (d) Clean longitudinal roll recovery.
        if physics.integrated_roll_degrees < SPEED_FLIP_MIN_INTEGRATED_ROLL_DEGREES {
            return None;
        }
        if physics.roll_axis_dominance < SPEED_FLIP_MIN_ROLL_AXIS_DOMINANCE {
            return None;
        }

        let mean_cancel_term = normalize_speed_flip_score(
            physics.mean_pitch_cancel,
            SPEED_FLIP_MIN_MEAN_PITCH_CANCEL,
            0.95,
        );
        let late_cancel_term = normalize_speed_flip_score(
            physics.late_pitch_cancel,
            SPEED_FLIP_MIN_LATE_PITCH_CANCEL,
            0.95,
        );
        let twin_pref_term = normalize_speed_flip_score(
            physics.twin_cancel_preference,
            SPEED_FLIP_MIN_TWIN_CANCEL_PREFERENCE,
            0.85,
        );
        let roll_dom_term = normalize_speed_flip_score(
            physics.roll_axis_dominance,
            SPEED_FLIP_MIN_ROLL_AXIS_DOMINANCE,
            0.99,
        );
        let onset_term = 1.0
            - normalize_speed_flip_score(
                onset,
                DODGE_CANCEL_EVAL_START_SECONDS,
                SPEED_FLIP_MAX_CANCEL_ONSET_SECONDS,
            );
        Some(
            (0.30 * mean_cancel_term
                + 0.20 * late_cancel_term
                + 0.20 * twin_pref_term
                + 0.20 * roll_dom_term
                + 0.10 * onset_term)
                .clamp(0.0, 1.0),
        )
    } else {
        // Model-free fallback when replicated dodge torque is absent (e.g. the
        // BakkesMod live path): detect the diagonal-to-pure-roll spin-axis
        // convergence signature directly from body-frame angular velocity.
        if physics.onset_pitch_axis_angle_degrees
            < SPEED_FLIP_FALLBACK_MIN_ONSET_PITCH_ANGLE_DEGREES
            || physics.onset_pitch_axis_angle_degrees
                > SPEED_FLIP_FALLBACK_MAX_ONSET_PITCH_ANGLE_DEGREES
        {
            return None;
        }
        if physics.mid_pitch_axis_angle_degrees > SPEED_FLIP_FALLBACK_MAX_MID_PITCH_ANGLE_DEGREES {
            return None;
        }
        if physics.roll_axis_convergence_degrees
            < SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_CONVERGENCE_DEGREES
        {
            return None;
        }
        if physics.integrated_roll_degrees < SPEED_FLIP_MIN_INTEGRATED_ROLL_DEGREES {
            return None;
        }
        if physics.roll_axis_dominance < SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_DOMINANCE {
            return None;
        }
        if let Some(rotation) = rotation
            && rotation.max_forward_deviation_degrees
                > SPEED_FLIP_FALLBACK_MAX_FORWARD_DEVIATION_DEGREES
        {
            return None;
        }

        let conv_term = normalize_speed_flip_score(
            physics.roll_axis_convergence_degrees,
            SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_CONVERGENCE_DEGREES,
            45.0,
        );
        let mid_axis_term = 1.0
            - normalize_speed_flip_score(
                physics.mid_pitch_axis_angle_degrees,
                0.0,
                SPEED_FLIP_FALLBACK_MAX_MID_PITCH_ANGLE_DEGREES,
            );
        let roll_dom_term = normalize_speed_flip_score(
            physics.roll_axis_dominance,
            SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_DOMINANCE,
            0.99,
        );
        Some((0.40 * conv_term + 0.30 * mid_axis_term + 0.30 * roll_dom_term).clamp(0.0, 1.0))
    }
}

/// Detects speed flips by classifying canonical `DodgeEvent` physics summaries
/// emitted by [`FlipImpulseCalculator`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpeedFlipCalculator {
    events: EventStream<SpeedFlipEvent>,
    kickoff_approach_active_last_frame: bool,
    kickoff_window_open: bool,
    current_kickoff_start_time: Option<f32>,
    last_kickoff_start_time: Option<f32>,
}

impl SpeedFlipCalculator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[SpeedFlipEvent] {
        self.events.all()
    }

    pub fn new_events(&self) -> &[SpeedFlipEvent] {
        self.events.new_events()
    }

    pub fn kickoff_window_open(&self) -> bool {
        self.kickoff_window_open
    }

    /// Whether we are inside a kickoff approach window.
    ///
    /// The opening kickoff reports `ball_has_been_hit == None` between the
    /// countdown ending and the first touch. Keep the countdown-opened window
    /// alive through that interval instead of requiring `Some(false)`.
    fn update_kickoff_window(&mut self, gameplay: &GameplayState) -> bool {
        self.kickoff_window_open =
            if gameplay.kickoff_countdown_active() || gameplay.ball_has_been_hit == Some(false) {
                true
            } else if gameplay.ball_has_been_hit == Some(true) {
                false
            } else {
                self.kickoff_window_open
            };
        self.kickoff_window_open
    }

    fn kickoff_motion_started(players: &PlayerFrameState) -> bool {
        players.players.iter().any(|player| {
            player.dodge_active
                || player
                    .speed()
                    .is_some_and(|speed| speed >= SPEED_FLIP_KICKOFF_MOTION_SPEED)
        })
    }

    fn update_kickoff_start_time(
        &mut self,
        frame: &FrameInfo,
        kickoff_approach_active: bool,
        players: &PlayerFrameState,
    ) {
        if !kickoff_approach_active {
            self.current_kickoff_start_time = None;
            return;
        }

        if self.current_kickoff_start_time.is_none() && Self::kickoff_motion_started(players) {
            self.current_kickoff_start_time = Some(frame.time);
            self.last_kickoff_start_time = Some(frame.time);
        }
    }

    fn time_since_kickoff_start(&self, dodge_time: f32) -> f32 {
        self.last_kickoff_start_time
            .filter(|kickoff_start_time| {
                let elapsed = dodge_time - *kickoff_start_time;
                (0.0..=SPEED_FLIP_MAX_START_AFTER_KICKOFF_SECONDS).contains(&elapsed)
            })
            .map(|kickoff_start_time| (dodge_time - kickoff_start_time).max(0.0))
            .unwrap_or(0.0)
    }

    fn classify_dodge(&self, frame: &FrameInfo, dodge: &DodgeEvent) -> Option<SpeedFlipEvent> {
        let physics = dodge.dodge_physics.as_ref()?;
        let rotation = dodge.dodge_rotation.as_ref()?;
        let confidence =
            score_speed_flip_from_dodge_physics(dodge.dodge_torque, Some(rotation), physics)?;

        Some(SpeedFlipEvent {
            time: dodge.time,
            frame: dodge.frame,
            resolved_time: frame.time,
            resolved_frame: frame.frame_number,
            player: dodge.player.clone(),
            is_team_0: dodge.is_team_0,
            time_since_kickoff_start: self.time_since_kickoff_start(dodge.time),
            start_position: physics.start_position,
            end_position: physics.end_position,
            start_speed: physics.start_speed,
            max_speed: physics.max_speed,
            forward_speed_gain: physics.forward_speed_gain,
            min_travel_alignment: physics.min_travel_alignment,
            max_forward_deviation_degrees: rotation.max_forward_deviation_degrees,
            roll_sweep_degrees: rotation.max_up_deviation_degrees,
            dodge_side_component: dodge.dodge_torque.map_or(0.0, |[x, _, _]| x),
            confidence,
        })
    }

    pub fn update_from_dodges(
        &mut self,
        frame: &FrameInfo,
        gameplay: &GameplayState,
        players: &PlayerFrameState,
        live_play_state: &LivePlayState,
        new_dodges: &[DodgeEvent],
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        let kickoff_approach_active = self.update_kickoff_window(gameplay);
        if !live_play_state.is_live_play && !kickoff_approach_active {
            self.current_kickoff_start_time = None;
            self.kickoff_approach_active_last_frame = false;
            return Ok(());
        }

        if kickoff_approach_active && !self.kickoff_approach_active_last_frame {
            self.current_kickoff_start_time = None;
        }

        self.update_kickoff_start_time(frame, kickoff_approach_active, players);

        for dodge in new_dodges {
            if let Some(event) = self.classify_dodge(frame, dodge) {
                self.events.push(event);
            }
        }

        self.kickoff_approach_active_last_frame = kickoff_approach_active;
        Ok(())
    }
}

#[cfg(test)]
#[path = "speed_flip_tests.rs"]
mod tests;
