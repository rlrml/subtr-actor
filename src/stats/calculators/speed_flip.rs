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
const SPEED_FLIP_FALLBACK_MIN_ONSET_PITCH_ANGLE_DEGREES: f32 = 16.0;
const SPEED_FLIP_FALLBACK_MAX_ONSET_PITCH_ANGLE_DEGREES: f32 = 78.0;
const SPEED_FLIP_FALLBACK_MAX_MID_PITCH_ANGLE_DEGREES: f32 = 14.0;
const SPEED_FLIP_FALLBACK_MAX_LATE_PITCH_ANGLE_DEGREES: f32 = 12.0;
const SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_CONVERGENCE_DEGREES: f32 = 14.0;
const SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_DOMINANCE: f32 = 0.78;
const SPEED_FLIP_FALLBACK_MAX_FORWARD_DEVIATION_DEGREES: f32 = 65.0;

/// During kickoff approach, only dodges this soon after the kickoff start are
/// annotated with a meaningful `time_since_kickoff_start`.
const SPEED_FLIP_MAX_START_AFTER_KICKOFF_SECONDS: f32 = 1.1;
/// Players reaching at least this speed are treated as moving for kickoff-start
/// timing.
const SPEED_FLIP_KICKOFF_MOTION_SPEED: f32 = 100.0;

/// Minimum seconds of active boost during the dodge window for a speed flip to
/// be tagged as boost-assisted rather than boostless.
const SPEED_FLIP_BOOSTED_MIN_DURATION_SECONDS: f32 = 0.05;
/// Quality score threshold for the `elite` speed-flip quality band.
pub(crate) const SPEED_FLIP_ELITE_QUALITY: f32 = 0.85;
/// Quality score threshold for the `solid` speed-flip quality band.
pub(crate) const SPEED_FLIP_SOLID_QUALITY: f32 = 0.70;

/// Whether a speed flip was executed with boost assistance or boostless.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SpeedFlipBoostMode {
    Boosted,
    Boostless,
}

impl SpeedFlipBoostMode {
    pub(crate) const fn label_value(self) -> &'static str {
        match self {
            Self::Boosted => "boosted",
            Self::Boostless => "boostless",
        }
    }
}

/// Primary execution flaw (or `Clean`) diagnosed from a speed flip's physics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SpeedFlipFlaw {
    Clean,
    LateCancel,
    WeakCancel,
    EarlyRelease,
    WideDodgeAngle,
    NarrowDodgeAngle,
    OverJumped,
    RoughRecovery,
    OffAxisBoost,
    NoseScrape,
}

impl SpeedFlipFlaw {
    pub(crate) const fn label_value(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::LateCancel => "late_cancel",
            Self::WeakCancel => "weak_cancel",
            Self::EarlyRelease => "early_release",
            Self::WideDodgeAngle => "wide_dodge_angle",
            Self::NarrowDodgeAngle => "narrow_dodge_angle",
            Self::OverJumped => "over_jumped",
            Self::RoughRecovery => "rough_recovery",
            Self::OffAxisBoost => "off_axis_boost",
            Self::NoseScrape => "nose_scrape",
        }
    }
}

pub(crate) const SPEED_FLIP_QUALITY_BAND_LABELS: [StatLabel; 3] = [
    StatLabel::new("quality_band", "elite"),
    StatLabel::new("quality_band", "solid"),
    StatLabel::new("quality_band", "rough"),
];

pub(crate) const SPEED_FLIP_BOOST_MODE_LABELS: [StatLabel; 2] = [
    StatLabel::new("boost_mode", "boosted"),
    StatLabel::new("boost_mode", "boostless"),
];

pub(crate) const SPEED_FLIP_FLAW_LABELS: [StatLabel; 10] = [
    StatLabel::new("primary_flaw", "clean"),
    StatLabel::new("primary_flaw", "late_cancel"),
    StatLabel::new("primary_flaw", "weak_cancel"),
    StatLabel::new("primary_flaw", "early_release"),
    StatLabel::new("primary_flaw", "wide_dodge_angle"),
    StatLabel::new("primary_flaw", "narrow_dodge_angle"),
    StatLabel::new("primary_flaw", "over_jumped"),
    StatLabel::new("primary_flaw", "rough_recovery"),
    StatLabel::new("primary_flaw", "off_axis_boost"),
    StatLabel::new("primary_flaw", "nose_scrape"),
];

pub(crate) fn speed_flip_quality_band_label(score: f32) -> StatLabel {
    let value = if score >= SPEED_FLIP_ELITE_QUALITY {
        "elite"
    } else if score >= SPEED_FLIP_SOLID_QUALITY {
        "solid"
    } else {
        "rough"
    };
    StatLabel::new("quality_band", value)
}

pub(crate) fn speed_flip_boost_mode_label(mode: SpeedFlipBoostMode) -> StatLabel {
    StatLabel::new("boost_mode", mode.label_value())
}

pub(crate) fn speed_flip_flaw_label(flaw: SpeedFlipFlaw) -> StatLabel {
    StatLabel::new("primary_flaw", flaw.label_value())
}

/// Execution-quality assessment and coaching telemetry for a detected speed flip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SpeedFlipQuality {
    /// Composite execution quality score in `[0, 1]`.
    pub overall_score: f32,
    /// Cancel reaction latency sub-score in `[0, 1]` (`1.0` at `<= 45 ms`,
    /// `0.0` at `>= 180 ms`).
    pub cancel_timing_score: f32,
    /// Cancel depth and sustained-hold sub-score in `[0, 1]`.
    pub cancel_hold_score: f32,
    /// Commanded dodge stick-angle efficiency sub-score in `[0, 1]` (peaks
    /// across the `22°–38°` off-forward speedflip sweet spot).
    pub dodge_angle_score: f32,
    /// Jump height and first-jump crispness sub-score in `[0, 1]`.
    pub jump_crispness_score: f32,
    /// End-of-flip roll uprightness and heading-alignment recovery sub-score in
    /// `[0, 1]`.
    pub recovery_score: f32,
    /// Boost thrust alignment sub-score in `[0, 1]` when boost was used during
    /// the flip (`None` for boostless speed flips).
    pub boost_efficiency_score: Option<f32>,
    /// Sub-frame estimated cancel onset reaction latency in milliseconds.
    pub cancel_onset_ms: Option<f32>,
    /// Commanded dodge stick angle off forward in degrees (`0°` = pure front
    /// flip, `30°` = controller sweet spot, `45°` = KBM diagonal).
    pub dodge_angle_off_forward_degrees: Option<f32>,
    /// Signed horizontal pre-turn yaw angle over the `0.25s` before dodge onset
    /// (degrees; positive = counter-steer away from the flip impulse side).
    pub pre_turn_angle_degrees: f32,
    /// Elapsed seconds between leaving the ground on first jump and dodging.
    pub first_jump_to_dodge_seconds: Option<f32>,
    /// Peak height (uu) reached during the active dodge window.
    pub max_height_during_dodge: f32,
    /// Car uprightness (`up.z` in `[-1, 1]`) at the end of the active dodge
    /// window (`~0.62s`).
    pub end_uprightness: f32,
    /// Horizontal heading-to-travel slip angle (degrees) at the end of the
    /// active dodge window.
    pub end_heading_alignment_degrees: f32,
    /// Whether boost was used during the active dodge window.
    pub boost_mode: SpeedFlipBoostMode,
    /// Seconds of active boost during the active dodge window.
    pub boost_active_duration_seconds: f32,
    /// Whether the car reached supersonic (`>= 2200 uu/s`) during the dodge
    /// window.
    pub reached_supersonic: bool,
    /// Whether the car's nose dipped steeply near the floor during the flip.
    pub nose_scrape_detected: bool,
    /// Primary execution bottleneck diagnosed for this flip (or `Clean`).
    pub primary_flaw: SpeedFlipFlaw,
}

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
    /// Execution-quality assessment and coaching diagnostics for this speed flip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quality: Option<SpeedFlipQuality>,
}

fn normalize_speed_flip_score(value: f32, min_value: f32, max_value: f32) -> f32 {
    if max_value <= min_value {
        return 0.0;
    }
    ((value - min_value) / (max_value - min_value)).clamp(0.0, 1.0)
}

/// Computes an execution-quality assessment and primary diagnostic flaw from
/// a detected speed flip's unified [`DodgePhysics`].
pub fn assess_speed_flip_quality(
    dodge_torque: Option<[f32; 3]>,
    physics: &DodgePhysics,
) -> SpeedFlipQuality {
    let cancel_onset_ms = physics
        .subframe_cancel_onset_seconds
        .or(physics.cancel_onset_seconds)
        .map(|seconds| seconds * 1000.0);
    let dodge_angle_off_forward_degrees = physics.stick_angle_off_forward_degrees;

    let cancel_timing_score = if let Some(onset_ms) = cancel_onset_ms {
        1.0 - normalize_speed_flip_score(onset_ms, 45.0, 180.0)
    } else {
        normalize_speed_flip_score(
            physics.roll_axis_convergence_degrees,
            SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_CONVERGENCE_DEGREES,
            45.0,
        )
    };

    let cancel_hold_score = if dodge_torque.is_some() {
        let mean_term = normalize_speed_flip_score(
            physics.mean_pitch_cancel,
            SPEED_FLIP_MIN_MEAN_PITCH_CANCEL,
            0.96,
        );
        let late_term = normalize_speed_flip_score(
            physics.late_pitch_cancel,
            SPEED_FLIP_MIN_LATE_PITCH_CANCEL,
            0.95,
        );
        let twin_term = normalize_speed_flip_score(
            physics.twin_cancel_preference,
            SPEED_FLIP_MIN_TWIN_CANCEL_PREFERENCE,
            0.85,
        );
        (0.50 * mean_term + 0.30 * late_term + 0.20 * twin_term).clamp(0.0, 1.0)
    } else {
        let mid_term = 1.0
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
        (0.50 * mid_term + 0.50 * roll_dom_term).clamp(0.0, 1.0)
    };

    let dodge_angle_score = if let Some(angle) = dodge_angle_off_forward_degrees {
        // Both controller (~25-35°) and directional-air-roll / KBM (~45°)
        // speed flips sit inside [22°, 46°]; wider side-biased flips (> 50°)
        // waste lateral impulse and narrower flips (< 20°) risk nose scrapes.
        if (22.0..=46.0).contains(&angle) {
            1.0
        } else if angle < 22.0 {
            normalize_speed_flip_score(angle, 10.0, 22.0)
        } else {
            1.0 - normalize_speed_flip_score(angle, 46.0, 75.0)
        }
    } else {
        let inferred_angle = (90.0 - physics.onset_pitch_axis_angle_degrees).clamp(0.0, 90.0);
        if (20.0..=48.0).contains(&inferred_angle) {
            1.0
        } else if inferred_angle < 20.0 {
            normalize_speed_flip_score(inferred_angle, 8.0, 20.0)
        } else {
            1.0 - normalize_speed_flip_score(inferred_angle, 48.0, 78.0)
        }
    };

    let height_term =
        1.0 - normalize_speed_flip_score(physics.max_height_during_dodge, 85.0, 145.0);
    let jump_crispness_score = if let Some(jump_delay) = physics.first_jump_to_dodge_seconds {
        let delay_term = 1.0 - normalize_speed_flip_score(jump_delay, 0.08, 0.26);
        (0.65 * height_term + 0.35 * delay_term).clamp(0.0, 1.0)
    } else {
        height_term
    };

    // At the end of the 0.62s flip-torque window (max roll rate 315°/s), the
    // car has rolled ~160-200° and is heading into its final air-roll recovery.
    // Clean recovery shows tight heading alignment, pure roll-axis dominance,
    // and strong roll progress without scraping the nose.
    let heading_term =
        1.0 - normalize_speed_flip_score(physics.end_heading_alignment_degrees, 8.0, 45.0);
    let roll_dom_term = normalize_speed_flip_score(
        physics.roll_axis_dominance,
        SPEED_FLIP_MIN_ROLL_AXIS_DOMINANCE,
        0.99,
    );
    let roll_progress_term =
        normalize_speed_flip_score(physics.integrated_roll_degrees, 130.0, 200.0);
    let scrape_penalty = if physics.nose_scrape_detected {
        0.25
    } else {
        0.0
    };
    let recovery_score = (0.45 * heading_term + 0.35 * roll_dom_term + 0.20 * roll_progress_term
        - scrape_penalty)
        .clamp(0.0, 1.0);

    let boosted = physics.boost_active_duration_seconds >= SPEED_FLIP_BOOSTED_MIN_DURATION_SECONDS;
    let boost_mode = if boosted {
        SpeedFlipBoostMode::Boosted
    } else {
        SpeedFlipBoostMode::Boostless
    };
    let boost_efficiency_score = boosted
        .then(|| {
            physics
                .boost_alignment_efficiency
                .map(|eff| normalize_speed_flip_score(eff, 0.55, 0.98))
        })
        .flatten();

    let pre_turn_bonus = if (3.0..=22.0).contains(&physics.pre_turn_angle_degrees) {
        0.03
    } else {
        0.0
    };

    let base_score = if let Some(boost_score) = boost_efficiency_score {
        0.25 * cancel_timing_score
            + 0.27 * cancel_hold_score
            + 0.13 * dodge_angle_score
            + 0.11 * jump_crispness_score
            + 0.14 * recovery_score
            + 0.10 * boost_score
    } else {
        0.28 * cancel_timing_score
            + 0.30 * cancel_hold_score
            + 0.14 * dodge_angle_score
            + 0.12 * jump_crispness_score
            + 0.16 * recovery_score
    };
    let overall_score = (base_score + pre_turn_bonus).clamp(0.0, 1.0);

    let primary_flaw = if physics.nose_scrape_detected {
        SpeedFlipFlaw::NoseScrape
    } else {
        let mut candidates: Vec<(f32, SpeedFlipFlaw)> = vec![
            (cancel_timing_score, SpeedFlipFlaw::LateCancel),
            (
                cancel_hold_score,
                if dodge_torque.is_some()
                    && physics.late_pitch_cancel + 0.12 < physics.mean_pitch_cancel
                    && physics.late_pitch_cancel < 0.72
                {
                    SpeedFlipFlaw::EarlyRelease
                } else {
                    SpeedFlipFlaw::WeakCancel
                },
            ),
            (
                dodge_angle_score,
                if dodge_angle_off_forward_degrees.is_some_and(|ang| ang < 22.0) {
                    SpeedFlipFlaw::NarrowDodgeAngle
                } else {
                    SpeedFlipFlaw::WideDodgeAngle
                },
            ),
            (jump_crispness_score, SpeedFlipFlaw::OverJumped),
            (recovery_score, SpeedFlipFlaw::RoughRecovery),
        ];
        if let Some(boost_score) = boost_efficiency_score {
            candidates.push((boost_score, SpeedFlipFlaw::OffAxisBoost));
        }
        let (worst_score, worst_flaw) = candidates
            .into_iter()
            .min_by(|left, right| left.0.total_cmp(&right.0))
            .unwrap_or((1.0, SpeedFlipFlaw::Clean));
        if overall_score >= 0.72 && worst_score >= 0.55 {
            SpeedFlipFlaw::Clean
        } else {
            worst_flaw
        }
    };

    SpeedFlipQuality {
        overall_score,
        cancel_timing_score,
        cancel_hold_score,
        dodge_angle_score,
        jump_crispness_score,
        recovery_score,
        boost_efficiency_score,
        cancel_onset_ms,
        dodge_angle_off_forward_degrees,
        pre_turn_angle_degrees: physics.pre_turn_angle_degrees,
        first_jump_to_dodge_seconds: physics.first_jump_to_dodge_seconds,
        max_height_during_dodge: physics.max_height_during_dodge,
        end_uprightness: physics.end_uprightness,
        end_heading_alignment_degrees: physics.end_heading_alignment_degrees,
        boost_mode,
        boost_active_duration_seconds: physics.boost_active_duration_seconds,
        reached_supersonic: physics.reached_supersonic,
        nose_scrape_detected: physics.nose_scrape_detected,
        primary_flaw,
    }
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
        if physics.mid_pitch_axis_angle_degrees.abs()
            > SPEED_FLIP_FALLBACK_MAX_MID_PITCH_ANGLE_DEGREES
        {
            return None;
        }
        if physics.late_pitch_axis_angle_degrees.abs()
            > SPEED_FLIP_FALLBACK_MAX_LATE_PITCH_ANGLE_DEGREES
        {
            return None;
        }
        let late_convergence =
            physics.onset_pitch_axis_angle_degrees - physics.late_pitch_axis_angle_degrees;
        if physics.roll_axis_convergence_degrees
            < SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_CONVERGENCE_DEGREES
            || late_convergence < SPEED_FLIP_FALLBACK_MIN_ROLL_AXIS_CONVERGENCE_DEGREES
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
                physics.mid_pitch_axis_angle_degrees.abs(),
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
        let quality = Some(assess_speed_flip_quality(dodge.dodge_torque, physics));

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
            quality,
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
