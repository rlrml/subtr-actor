use super::*;

/// Evaluation horizon for dodge rotation and flip-cancel physics. Ends just
/// inside Rocket League's 0.65s active flip-torque phase (`FLIP_TORQUE_TIME`)
/// so the entire torque-application window is observed without sampling
/// post-flip recovery.
pub(crate) const DODGE_PHYSICS_WINDOW_SECONDS: f32 = 0.62;
/// Start of the pitch-cancel averaging window (after human stick-travel /
/// reaction onset).
pub(crate) const DODGE_CANCEL_EVAL_START_SECONDS: f32 = 0.08;
/// End of the pitch-cancel averaging window.
pub(crate) const DODGE_CANCEL_EVAL_END_SECONDS: f32 = 0.60;
/// Start of the late pitch-cancel window used to distinguish sustained flip
/// cancels from brief dips / early releases that un-cancel mid-flip.
pub(crate) const DODGE_CANCEL_LATE_START_SECONDS: f32 = 0.35;
/// Start of the twin-error comparison window (once uncancelled and cancelled
/// trajectories have meaningfully separated).
const DODGE_TWIN_ERROR_START_SECONDS: f32 = 0.15;
/// Start of the mid-flip window for model-free angular-axis convergence and
/// yaw air-control activity.
const DODGE_AXIS_MID_START_SECONDS: f32 = 0.20;
/// End of the mid-flip window for model-free angular-axis convergence.
const DODGE_AXIS_MID_END_SECONDS: f32 = 0.58;
/// Instantaneous inferred pitch-cancel threshold treated as actively cancelling.
pub(crate) const DODGE_CANCEL_ACTIVE_THRESHOLD: f32 = 0.60;
/// Maximum time since last ground contact for a dodge to count as ground-launched.
pub(crate) const DODGE_GROUND_LAUNCH_MAX_GAP_SECONDS: f32 = 0.35;
/// Ceiling on dodge-start height for a ground-launched dodge.
pub(crate) const DODGE_GROUND_LAUNCH_MAX_START_Z: f32 = 130.0;
/// Below this horizontal speed, travel direction is too noisy for nose-to-travel
/// alignment measurement.
const DODGE_MIN_TRAVEL_ALIGNMENT_SPEED: f32 = 200.0;
/// Early-landing ceiling for classifying a dodge as a wavedash in the unified
/// dodge taxonomy.
const DODGE_WAVEDASH_MAX_LANDING_SECONDS: f32 = 0.35;

/// Rocket League physics tick (120 Hz).
const RL_PHYSICS_TICK_SECONDS: f32 = 1.0 / 120.0;
/// Car maximum angular speed in rad/s (`CAR_MAX_ANG_SPEED`).
const RL_CAR_MAX_ANGULAR_SPEED_RAD: f32 = 5.5;
/// Body-frame roll angular acceleration (rad/s^2) per unit replicated
/// `DodgeTorque.x` (max `|DodgeTorque.x| ≈ 2.60`, giving ~251 rad/s^2).
const RL_DODGE_ROLL_ACCEL_PER_TORQUE: f32 = 96.7;
/// Body-frame pitch angular acceleration (rad/s^2) per unit replicated
/// `DodgeTorque.y` (max `|DodgeTorque.y| ≈ 2.24`, giving ~226 rad/s^2 and
/// matching the empirical uncancelled steady-state ratio `w_pitch/w_roll ≈
/// 1.044 * (tq_y/tq_x)`).
const RL_DODGE_PITCH_ACCEL_PER_TORQUE: f32 = 101.0;
/// Maximum replicated roll torque component (`|DodgeTorque.x|`) for stick-angle
/// normalization.
const RL_MAX_DODGE_ROLL_TORQUE: f32 = 2.60;
/// Maximum replicated pitch torque component (`|DodgeTorque.y|`) for stick-angle
/// normalization.
const RL_MAX_DODGE_PITCH_TORQUE: f32 = 2.24;
/// Rocket League supersonic speed threshold (uu/s).
pub(crate) const RL_SUPERSONIC_SPEED: f32 = 2200.0;
/// Earliest elapsed seconds after dodge onset at which sub-frame cancel onset
/// latency is measured (allows detecting fast 20-60 ms pro cancels while
/// keeping the detection averaging window fixed at `[0.08s, 0.60s]`).
const DODGE_SUBFRAME_CANCEL_MIN_ELAPSED_SECONDS: f32 = 0.02;
/// Reconstructed pitch-cancel threshold for sub-frame onset interpolation.
const DODGE_SUBFRAME_CANCEL_THRESHOLD: f32 = 0.45;
/// Floor height ceiling for flagging a nose scrape when the nose pitches steeply
/// downward during a dodge.
const DODGE_NOSE_SCRAPE_MAX_Z: f32 = 42.0;
/// Downward nose `forward.z` threshold for flagging a nose scrape near the floor.
const DODGE_NOSE_SCRAPE_MAX_FORWARD_Z: f32 = -0.45;
/// Pre-dodge window (seconds) used to measure counter-steer pre-turn yaw.
pub(crate) const DODGE_PRE_TURN_WINDOW_SECONDS: f32 = 0.25;
/// Threshold separating replay centi-rad/s angular velocity (saturates at 550)
/// from live rad/s angular velocity (saturates at 5.5).
const REPLAY_ANGULAR_VELOCITY_SCALE_THRESHOLD: f32 = 20.0;
/// Minimum angular speed in the body roll/pitch plane (`hypot(w_x, w_y)`, rad/s)
/// before measuring the model-free spin-axis pitch angle. Excludes pre-torque
/// yaw-only frames where `|w_z| > 1` while roll and pitch are near zero.
const DODGE_SPIN_PLANE_MIN_ANGULAR_SPEED_RAD: f32 = 2.5;

/// Canonical mutually-exclusive physics classification of a dodge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DodgeMechanicKind {
    SpeedFlip,
    AerialFlipCancel,
    Wavedash,
    FrontFlip,
    BackFlip,
    SideFlip,
    DiagonalFlip,
    Stall,
    Other,
}

/// Canonical rigid-body physics summary of a dodge over its active torque
/// window (`0..0.62s`), including inverse-dynamics pitch-cancel recovery,
/// two-sided counterfactual twin comparison, model-free angular-axis
/// convergence, and unified mechanic classification.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct DodgePhysics {
    /// End time of the dodge physics evaluation window.
    pub window_end_time: f32,
    /// End frame of the dodge physics evaluation window.
    pub window_end_frame: usize,
    pub start_position: [f32; 3],
    pub end_position: [f32; 3],
    pub start_speed: f32,
    pub max_speed: f32,
    /// Peak gain in horizontal speed along the car's dodge-start heading.
    pub forward_speed_gain: f32,
    /// Forward-diagonal score in `[0, 1]` from replicated dodge torque, peaking
    /// at 45 degrees forward-diagonal and falling to 0 for pure forward, pure
    /// side, or backward dodges (`None` when dodge torque is unavailable).
    pub forward_diagonal_score: Option<f32>,
    /// Pitch angle of replicated dodge torque in degrees (`atan2(y, |x|)`);
    /// 90 = pure front flip, 0 = pure side flip, -90 = pure backflip.
    pub torque_pitch_angle_degrees: Option<f32>,
    /// Commanded dodge stick angle off forward in degrees (`[0°, 180°]`) after
    /// removing Rocket League's `(2.60, 2.24)` roll/pitch torque-ellipse scaling:
    /// `0°` = pure front flip, `30°` = controller speedflip sweet spot, `45°` =
    /// KBM diagonal, `90°` = side flip, `180°` = backflip.
    pub stick_angle_off_forward_degrees: Option<f32>,
    /// Elapsed seconds between the car's last ground contact (first jump
    /// takeoff) and dodge onset, when `ground_launch` is true.
    pub first_jump_to_dodge_seconds: Option<f32>,
    /// Signed horizontal pre-turn yaw angle (degrees) over the `0.25s` leading
    /// into dodge onset, canonicalized by flip side: positive means counter-
    /// steering away from the flip impulse direction, negative means turning
    /// into it.
    pub pre_turn_angle_degrees: f32,
    /// Time-averaged reconstructed opposing pitch-cancel input in `[0, 1]` over
    /// `[0.08s, 0.60s]` from exact 120 Hz dodge-torque inverse dynamics.
    pub mean_pitch_cancel: f32,
    /// Time-averaged reconstructed opposing pitch-cancel input over the late
    /// window `[0.35s, 0.60s]`. Stays high for sustained cancels and drops near
    /// zero when the player releases early and un-cancels the flip.
    pub late_pitch_cancel: f32,
    /// Total duration (seconds) inside `[0.08s, 0.60s]` where reconstructed
    /// pitch cancel was at least `0.60`.
    pub cancel_duration_seconds: f32,
    /// Elapsed seconds after dodge onset when reconstructed pitch cancel first
    /// reached `0.60` inside `[0.08s, 0.60s]`, if ever.
    pub cancel_onset_seconds: Option<f32>,
    /// Sub-frame interpolated cancel onset latency (seconds) measured from the
    /// first frame (`>= 0.02s`) where reconstructed pitch cancel reaches `0.45`.
    /// Captures fast pro cancels (`20-60 ms`) without shifting the detection
    /// window.
    pub subframe_cancel_onset_seconds: Option<f32>,
    /// Peak angle (degrees) between the observed car nose and the counterfactual
    /// uncancelled rigid-body twin simulated from the same onset state and
    /// `DodgeTorque`.
    pub twin_forward_divergence_degrees: f32,
    /// Peak geodesic `SO(3)` orientation distance (degrees) between the observed
    /// car and the counterfactual uncancelled rigid-body twin.
    pub twin_orientation_divergence_degrees: f32,
    /// Time-averaged nose angle error (degrees) against the counterfactual
    /// uncancelled twin (`c = 0`) over `[0.15s, 0.62s]`.
    pub uncancelled_twin_forward_error_degrees: f32,
    /// Time-averaged nose angle error (degrees) against the counterfactual
    /// ideal-cancelled twin (`c = 1` for `t >= 0.08s`) over `[0.15s, 0.62s]`.
    pub cancelled_twin_forward_error_degrees: f32,
    /// Normalized two-sided twin likelihood preference in `[-1, 1]`:
    /// `(uncancelled_err - cancelled_err) / (uncancelled_err + cancelled_err)`.
    /// Strongly positive when the observed nose tracks the cancelled twin much
    /// better than the uncancelled twin.
    pub twin_cancel_preference: f32,
    /// First settled body-frame spin-axis pitch angle (`atan2(w_pitch, |w_roll|)`)
    /// in degrees during early onset (`[0, 0.08s]`) once roll/pitch spin builds.
    /// Model-free signal that works without `DodgeTorque`.
    pub onset_pitch_axis_angle_degrees: f32,
    /// Time-averaged body-frame spin-axis pitch angle (`atan2(w_pitch, |w_roll|)`)
    /// over `[0.20s, 0.58s]`. Collapses toward 0 during a cancelled speed flip
    /// and stays near `onset_pitch_axis_angle_degrees` during an uncancelled flip.
    pub mid_pitch_axis_angle_degrees: f32,
    /// Time-averaged body-frame spin-axis pitch angle (`atan2(w_pitch, |w_roll|)`)
    /// over the late window `[0.35s, 0.58s]`. Distinguishes sustained cancels
    /// from mid-flip collision dips or early releases that revert to uncancelled
    /// pitch.
    #[serde(default)]
    pub late_pitch_axis_angle_degrees: f32,
    /// Model-free angular-axis convergence toward pure longitudinal roll
    /// (`onset_pitch_axis_angle_degrees - mid_pitch_axis_angle_degrees`). Near
    /// 0 for uncancelled diagonal flips and pure side flips; strongly positive
    /// (`+20°..+70°`) for cancelled forward-diagonal speed flips.
    pub roll_axis_convergence_degrees: f32,
    /// Time-averaged body-frame yaw angular speed (`|w_yaw|`, rad/s) over
    /// `[0.20s, 0.58s]`. In Rocket League, `doAirControl` is locked off during
    /// uncancelled dodges, so sustained yaw activity indicates unlocked air
    /// control (cancel/stall) or contact.
    pub air_control_yaw_activity_rad_per_sec: f32,
    /// Signed longitudinal roll (degrees) integrated over the active dodge
    /// window in the commanded roll direction (or unsigned absolute roll when
    /// `DodgeTorque` is unavailable).
    pub integrated_roll_degrees: f32,
    /// Time-averaged fraction of total angular speed aligned with longitudinal
    /// roll over `[0.08s, 0.60s]`. Approaches 1.0 during a clean cancelled roll.
    pub roll_axis_dominance: f32,
    /// Highest world-z reached by the car's nose during the active dodge window.
    /// Catches un-cancelled flips whose nose pitches skyward.
    pub max_forward_z: f32,
    /// Minimum cosine alignment between horizontal nose direction and horizontal
    /// travel direction over the active dodge window.
    pub min_travel_alignment: f32,
    /// Whether the dodge fired shortly after leaving the ground at jump height.
    pub ground_launch: bool,
    /// Peak car z-height observed during the active dodge window.
    pub max_height_during_dodge: f32,
    /// Elapsed seconds when the car first touched back down on the floor during
    /// the dodge window, if it landed early (e.g. a wavedash).
    pub early_landing_seconds: Option<f32>,
    /// Total seconds during the active dodge window with boost active.
    pub boost_active_duration_seconds: f32,
    /// Cosine-weighted alignment in `[0, 1]` between horizontal nose direction
    /// and travel direction while boosting during the dodge window (`None` when
    /// boost was not used).
    pub boost_alignment_efficiency: Option<f32>,
    /// Whether the car reached supersonic (`>= 2200 uu/s`) during the dodge window.
    pub reached_supersonic: bool,
    /// Car uprightness (`up.z` in `[-1, 1]`) at the end of the dodge window.
    pub end_uprightness: f32,
    /// Horizontal angle (degrees, `[0°, 180°]`) between the car's nose and
    /// travel direction at the end of the dodge window.
    pub end_heading_alignment_degrees: f32,
    /// Whether the nose dipped steeply downward near floor height during the
    /// dodge (nose scrape).
    pub nose_scrape_detected: bool,
    /// Canonical mutually-exclusive mechanic classification for this dodge.
    pub mechanic_kind: DodgeMechanicKind,
}

/// Forward-diagonal score in `[0, 1]` from replicated car-relative dodge torque.
///
/// `y` is the forward/back component (`> 0` forward) and `x` is the side roll
/// component. Peaks at 1.0 for a 45-degree forward diagonal (`sin(2θ)`) and
/// falls to 0 for pure forward, pure side, and backward dodges.
pub(crate) fn dodge_forward_diagonal_score(torque: glam::Vec3) -> f32 {
    let forward = torque.y;
    let side = torque.x.abs();
    if forward <= 0.0 {
        return 0.0;
    }

    let mag_sq = side * side + forward * forward;
    if mag_sq <= f32::EPSILON {
        return 0.0;
    }

    (2.0 * forward * side / mag_sq).clamp(0.0, 1.0)
}

/// Pitch angle (degrees) of replicated dodge torque: `atan2(y, |x|)`.
pub(crate) fn dodge_torque_pitch_angle_degrees(torque: glam::Vec3) -> f32 {
    torque.y.atan2(torque.x.abs()).to_degrees()
}

/// Commanded dodge stick angle off forward in degrees (`[0°, 180°]`) after
/// normalizing out Rocket League's `(2.60, 2.24)` roll/pitch torque ellipse.
pub(crate) fn dodge_stick_angle_off_forward_degrees(torque: glam::Vec3) -> f32 {
    let norm_side = torque.x.abs() / RL_MAX_DODGE_ROLL_TORQUE;
    let norm_forward = torque.y / RL_MAX_DODGE_PITCH_TORQUE;
    if norm_side <= f32::EPSILON && norm_forward.abs() <= f32::EPSILON {
        return 0.0;
    }
    norm_side.atan2(norm_forward).to_degrees()
}

/// Returns the car's body-frame angular velocity in `rad/s`.
///
/// Prefers `rigid_body.angular_velocity` (auto-converting replay `0.01 rad/s`
/// values above 20 into `rad/s`), falling back to exact shortest-arc quaternion
/// finite-differencing when angular velocity is absent or zero while the body
/// rotated (such as in synthetic fixtures or incomplete frames).
pub(crate) fn body_angular_velocity_rad(
    prev_rotation: Option<glam::Quat>,
    rotation: glam::Quat,
    raw_angular_velocity: Option<&boxcars::Vector3f>,
    dt: f32,
) -> glam::Vec3 {
    if let Some(raw) = raw_angular_velocity {
        let world_w = vec_to_glam(raw);
        let mag = world_w.length();
        if mag > 1e-4 {
            let scale = if mag > REPLAY_ANGULAR_VELOCITY_SCALE_THRESHOLD {
                0.01
            } else {
                1.0
            };
            return (rotation.inverse() * world_w) * scale;
        }
    }

    if let Some(prev) = prev_rotation
        && dt > 1e-4
    {
        let mut delta = (prev.inverse() * rotation).normalize();
        if delta.w < 0.0 {
            delta = -delta;
        }
        let sin_half = glam::Vec3::new(delta.x, delta.y, delta.z).length();
        if sin_half > 1e-6 {
            let angle = 2.0 * sin_half.atan2(delta.w);
            let axis = glam::Vec3::new(delta.x, delta.y, delta.z) / sin_half;
            return axis * (angle / dt);
        }
    }

    glam::Vec3::ZERO
}

/// Advances body-frame angular velocity (`rad/s`) over `dt` seconds under Rocket
/// League's 120 Hz dodge-torque physics with opposing pitch-cancel fraction
/// `pitch_cancel` in `[0, 1]` (`0 = uncancelled`, `1 = full pitch cancel`).
pub(crate) fn step_dodge_angular_velocity(
    mut w_body_rad: glam::Vec3,
    dodge_torque: glam::Vec3,
    pitch_cancel: f32,
    dt: f32,
) -> glam::Vec3 {
    if dt <= 0.0 {
        return w_body_rad;
    }
    let steps = ((dt / RL_PHYSICS_TICK_SECONDS).round() as usize).max(1);
    let h = dt / steps as f32;
    let cancel = pitch_cancel.clamp(0.0, 1.0);
    let ax = RL_DODGE_ROLL_ACCEL_PER_TORQUE * dodge_torque.x;
    let ay = RL_DODGE_PITCH_ACCEL_PER_TORQUE * dodge_torque.y * (1.0 - cancel);

    for _ in 0..steps {
        w_body_rad.x += ax * h;
        w_body_rad.y += ay * h;
        let mag = w_body_rad.length();
        if mag > RL_CAR_MAX_ANGULAR_SPEED_RAD {
            w_body_rad *= RL_CAR_MAX_ANGULAR_SPEED_RAD / mag;
        }
    }
    w_body_rad
}

/// Advances both orientation quaternion and body-frame angular velocity
/// (`rad/s`) over `dt` seconds under Rocket League's 120 Hz dodge-torque model.
pub(crate) fn step_dodge_state(
    mut rotation: glam::Quat,
    mut w_body_rad: glam::Vec3,
    dodge_torque: glam::Vec3,
    pitch_cancel: f32,
    dt: f32,
) -> (glam::Quat, glam::Vec3) {
    if dt <= 0.0 {
        return (rotation, w_body_rad);
    }
    let steps = ((dt / RL_PHYSICS_TICK_SECONDS).round() as usize).max(1);
    let h = dt / steps as f32;
    let cancel = pitch_cancel.clamp(0.0, 1.0);
    let ax = RL_DODGE_ROLL_ACCEL_PER_TORQUE * dodge_torque.x;
    let ay = RL_DODGE_PITCH_ACCEL_PER_TORQUE * dodge_torque.y * (1.0 - cancel);

    for _ in 0..steps {
        w_body_rad.x += ax * h;
        w_body_rad.y += ay * h;
        let mag = w_body_rad.length();
        if mag > RL_CAR_MAX_ANGULAR_SPEED_RAD {
            w_body_rad *= RL_CAR_MAX_ANGULAR_SPEED_RAD / mag;
        }
        let angle = w_body_rad.length() * h;
        if angle > 1e-6 {
            rotation =
                (rotation * glam::Quat::from_axis_angle(w_body_rad.normalize(), angle)).normalize();
        }
    }
    (rotation, w_body_rad)
}

/// Inverts the 120 Hz dodge-torque step over `dt` to recover the player's hidden
/// opposing pitch-cancel fraction `c_hat` in `[0, 1]` that best explains the
/// observed body-frame pitch angular velocity `w_next_rad.y`.
pub(crate) fn infer_pitch_cancel(
    w_prev_rad: glam::Vec3,
    w_next_rad: glam::Vec3,
    dodge_torque: glam::Vec3,
    dt: f32,
) -> f32 {
    if dt <= 1e-4 || dodge_torque.y.abs() <= 0.15 {
        return 0.0;
    }

    let w_uncancelled = step_dodge_angular_velocity(w_prev_rad, dodge_torque, 0.0, dt);
    let w_full_cancel = step_dodge_angular_velocity(w_prev_rad, dodge_torque, 1.0, dt);
    let sgn = dodge_torque.y.signum();

    if (w_next_rad.y - w_uncancelled.y) * sgn >= -0.05 {
        return 0.0;
    }
    if (w_next_rad.y - w_full_cancel.y) * sgn <= 0.0 {
        return 1.0;
    }

    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        let w_mid = step_dodge_angular_velocity(w_prev_rad, dodge_torque, mid, dt);
        if (w_mid.y - w_next_rad.y) * sgn > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Classifies a finalized dodge's unified physics into a mutually-exclusive
/// [`DodgeMechanicKind`].
pub(crate) fn classify_dodge_mechanic(
    dodge_torque: Option<[f32; 3]>,
    rotation: Option<&DodgeRotation>,
    physics: &DodgePhysics,
) -> DodgeMechanicKind {
    if physics
        .early_landing_seconds
        .is_some_and(|landing| landing <= DODGE_WAVEDASH_MAX_LANDING_SECONDS)
    {
        return DodgeMechanicKind::Wavedash;
    }

    if speed_flip::score_speed_flip_from_dodge_physics(dodge_torque, rotation, physics).is_some() {
        return DodgeMechanicKind::SpeedFlip;
    }

    if let Some([tq_x, tq_y, _]) = dodge_torque {
        let mag = (tq_x * tq_x + tq_y * tq_y).sqrt();
        if mag < 0.25 {
            return DodgeMechanicKind::Stall;
        }
        if !physics.ground_launch
            && physics.mean_pitch_cancel >= 0.55
            && physics.cancel_duration_seconds >= 0.25
        {
            return DodgeMechanicKind::AerialFlipCancel;
        }
        let pitch_angle = tq_y.atan2(tq_x.abs()).to_degrees();
        if pitch_angle >= 70.0 {
            return DodgeMechanicKind::FrontFlip;
        }
        if pitch_angle <= -70.0 {
            return DodgeMechanicKind::BackFlip;
        }
        if pitch_angle.abs() <= 15.0 {
            return DodgeMechanicKind::SideFlip;
        }
        return DodgeMechanicKind::DiagonalFlip;
    }

    DodgeMechanicKind::Other
}

/// Per-dodge physics tracker maintained during the active dodge torque window.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DodgePhysicsTracker {
    start_time: f32,
    latest_time: f32,
    latest_frame: usize,
    start_position: [f32; 3],
    end_position: [f32; 3],
    start_heading_xy: glam::Vec2,
    start_speed: f32,
    start_forward_speed: f32,
    max_speed: f32,
    max_forward_speed: f32,
    ground_launch: bool,
    first_jump_to_dodge_seconds: Option<f32>,
    /// Raw horizontal turn toward the car's local right axis (`+Y`) over the
    /// `0.25s` before dodge onset, in degrees. Canonicalized into flip-side
    /// counter-steer in `finish` once `dodge_torque` (or onset roll) is known.
    raw_pre_turn_right_degrees: f32,
    max_height_during_dodge: f32,
    early_landing_seconds: Option<f32>,
    dodge_torque: Option<glam::Vec3>,
    prev_time: f32,
    prev_rotation: glam::Quat,
    start_w_body_rad: glam::Vec3,
    prev_w_body_rad: glam::Vec3,
    latest_airborne_rotation: glam::Quat,
    latest_airborne_velocity: glam::Vec3,
    uncancelled_twin_rotation: glam::Quat,
    uncancelled_twin_w_body_rad: glam::Vec3,
    cancelled_twin_rotation: glam::Quat,
    cancelled_twin_w_body_rad: glam::Vec3,
    twin_seeded: bool,
    sum_pitch_cancel: f32,
    dt_pitch_cancel: f32,
    sum_late_pitch_cancel: f32,
    dt_late_pitch_cancel: f32,
    cancel_duration_seconds: f32,
    cancel_onset_seconds: Option<f32>,
    subframe_cancel_onset_seconds: Option<f32>,
    twin_forward_divergence_degrees: f32,
    twin_orientation_divergence_degrees: f32,
    sum_uncancelled_twin_fwd_err: f32,
    sum_cancelled_twin_fwd_err: f32,
    dt_twin_err: f32,
    onset_pitch_axis_angle_degrees: Option<f32>,
    sum_mid_pitch_axis_angle: f32,
    dt_mid_pitch_axis_angle: f32,
    sum_late_pitch_axis_angle: f32,
    dt_late_pitch_axis_angle: f32,
    sum_yaw_activity: f32,
    dt_yaw_activity: f32,
    integrated_roll_rad: f32,
    sum_roll_dominance: f32,
    dt_roll_dominance: f32,
    max_forward_z: f32,
    min_travel_alignment: f32,
    boost_active_duration_seconds: f32,
    sum_boost_alignment: f32,
    nose_scrape_detected: bool,
}

impl DodgePhysicsTracker {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        frame: &FrameInfo,
        position: glam::Vec3,
        velocity: glam::Vec3,
        rotation: glam::Quat,
        raw_angular_velocity: Option<&boxcars::Vector3f>,
        dodge_torque: Option<glam::Vec3>,
        ground_launch: bool,
        first_jump_to_dodge_seconds: Option<f32>,
        raw_pre_turn_right_degrees: f32,
    ) -> Self {
        let start_forward = rotation * glam::Vec3::X;
        let start_heading_xy = start_forward.truncate().normalize_or_zero();
        let start_speed = velocity.length();
        let start_forward_speed = if start_heading_xy.length_squared() > f32::EPSILON {
            velocity.truncate().dot(start_heading_xy)
        } else {
            0.0
        };
        let w0_body_rad = body_angular_velocity_rad(None, rotation, raw_angular_velocity, 0.0);
        let w0_xy = w0_body_rad.x.hypot(w0_body_rad.y);
        let onset_pitch_axis_angle_degrees = (w0_xy >= DODGE_SPIN_PLANE_MIN_ANGULAR_SPEED_RAD)
            .then(|| w0_body_rad.y.atan2(w0_body_rad.x.abs()).to_degrees());

        Self {
            start_time: frame.time,
            latest_time: frame.time,
            latest_frame: frame.frame_number,
            start_position: position.to_array(),
            end_position: position.to_array(),
            start_heading_xy,
            start_speed,
            start_forward_speed,
            max_speed: start_speed,
            max_forward_speed: start_forward_speed,
            ground_launch,
            first_jump_to_dodge_seconds,
            raw_pre_turn_right_degrees,
            max_height_during_dodge: position.z,
            early_landing_seconds: None,
            dodge_torque,
            prev_time: frame.time,
            prev_rotation: rotation,
            start_w_body_rad: w0_body_rad,
            prev_w_body_rad: w0_body_rad,
            latest_airborne_rotation: rotation,
            latest_airborne_velocity: velocity,
            uncancelled_twin_rotation: rotation,
            uncancelled_twin_w_body_rad: w0_body_rad,
            cancelled_twin_rotation: rotation,
            cancelled_twin_w_body_rad: w0_body_rad,
            twin_seeded: dodge_torque.is_some(),
            sum_pitch_cancel: 0.0,
            dt_pitch_cancel: 0.0,
            sum_late_pitch_cancel: 0.0,
            dt_late_pitch_cancel: 0.0,
            cancel_duration_seconds: 0.0,
            cancel_onset_seconds: None,
            subframe_cancel_onset_seconds: None,
            twin_forward_divergence_degrees: 0.0,
            twin_orientation_divergence_degrees: 0.0,
            sum_uncancelled_twin_fwd_err: 0.0,
            sum_cancelled_twin_fwd_err: 0.0,
            dt_twin_err: 0.0,
            onset_pitch_axis_angle_degrees,
            sum_mid_pitch_axis_angle: 0.0,
            dt_mid_pitch_axis_angle: 0.0,
            sum_late_pitch_axis_angle: 0.0,
            dt_late_pitch_axis_angle: 0.0,
            sum_yaw_activity: 0.0,
            dt_yaw_activity: 0.0,
            integrated_roll_rad: 0.0,
            sum_roll_dominance: 0.0,
            dt_roll_dominance: 0.0,
            max_forward_z: start_forward.z,
            min_travel_alignment: 1.0,
            boost_active_duration_seconds: 0.0,
            sum_boost_alignment: 0.0,
            nose_scrape_detected: position.z <= DODGE_NOSE_SCRAPE_MAX_Z
                && start_forward.z <= DODGE_NOSE_SCRAPE_MAX_FORWARD_Z,
        }
    }

    pub(crate) fn dodge_torque(&self) -> Option<glam::Vec3> {
        self.dodge_torque
    }

    pub(crate) fn update(&mut self, frame: &FrameInfo, player: &PlayerSample) {
        let elapsed = frame.time - self.start_time;
        if elapsed <= 0.0 || elapsed > DODGE_PHYSICS_WINDOW_SECONDS {
            return;
        }

        let Some(rigid_body) = player.rigid_body.as_ref() else {
            return;
        };
        let position = vec_to_glam(&rigid_body.location);
        let rotation = quat_to_glam(&rigid_body.rotation);
        let step_dt = frame.time - self.prev_time;

        // If dodge torque replicated a frame late, adopt it before the cancel
        // evaluation window opens and seed both counterfactual twins here.
        if self.dodge_torque.is_none()
            && elapsed <= DODGE_CANCEL_EVAL_START_SECONDS
            && let Some(torque) = player.dodge_torque
        {
            self.dodge_torque = Some(torque);
            let w_seed = body_angular_velocity_rad(
                Some(self.prev_rotation),
                rotation,
                rigid_body.angular_velocity.as_ref(),
                step_dt,
            );
            self.uncancelled_twin_rotation = rotation;
            self.uncancelled_twin_w_body_rad = w_seed;
            self.cancelled_twin_rotation = rotation;
            self.cancelled_twin_w_body_rad = w_seed;
            self.twin_seeded = true;
        }

        if self.early_landing_seconds.is_none()
            && elapsed > 0.05
            && position.z <= PLAYER_GROUND_Z_THRESHOLD
        {
            self.early_landing_seconds = Some(elapsed);
        }

        let airborne = self.early_landing_seconds.is_none();
        let forward = rotation * glam::Vec3::X;
        if airborne {
            self.end_position = position.to_array();
            self.max_height_during_dodge = self.max_height_during_dodge.max(position.z);
            self.latest_time = frame.time;
            self.latest_frame = frame.frame_number;
            self.latest_airborne_rotation = rotation;
            if position.z <= DODGE_NOSE_SCRAPE_MAX_Z && forward.z <= DODGE_NOSE_SCRAPE_MAX_FORWARD_Z
            {
                self.nose_scrape_detected = true;
            }

            let mut target_xy = self.start_heading_xy;
            if let Some(velocity) = player.velocity() {
                self.latest_airborne_velocity = velocity;
                self.max_speed = self.max_speed.max(velocity.length());
                let velocity_xy = velocity.truncate();
                if self.start_heading_xy.length_squared() > f32::EPSILON {
                    self.max_forward_speed = self
                        .max_forward_speed
                        .max(velocity_xy.dot(self.start_heading_xy));
                }
                if velocity_xy.length() >= DODGE_MIN_TRAVEL_ALIGNMENT_SPEED {
                    let forward_xy = forward.truncate().normalize_or_zero();
                    let travel_xy = velocity_xy.normalize_or_zero();
                    target_xy = travel_xy;
                    if forward_xy.length_squared() > f32::EPSILON
                        && travel_xy.length_squared() > f32::EPSILON
                    {
                        self.min_travel_alignment =
                            self.min_travel_alignment.min(forward_xy.dot(travel_xy));
                    }
                }
            }

            if step_dt > 1e-4 && player.boost_active {
                self.boost_active_duration_seconds += step_dt;
                let forward_xy = forward.truncate().normalize_or_zero();
                let alignment = if forward_xy.length_squared() > f32::EPSILON
                    && target_xy.length_squared() > f32::EPSILON
                {
                    forward_xy.dot(target_xy).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                self.sum_boost_alignment += alignment * step_dt;
            }
        }

        let w_body_rad = body_angular_velocity_rad(
            Some(self.prev_rotation),
            rotation,
            rigid_body.angular_velocity.as_ref(),
            step_dt,
        );

        if step_dt > 1e-4 && airborne && player.dodge_active {
            self.max_forward_z = self.max_forward_z.max(forward.z);

            let w_mag = w_body_rad.length();
            let w_xy = w_body_rad.x.hypot(w_body_rad.y);
            if elapsed <= DODGE_CANCEL_EVAL_START_SECONDS
                && self.onset_pitch_axis_angle_degrees.is_none()
            {
                // Subtract onset body spin so pre-dodge jump pitch does not
                // bias a side-flip's onset axis toward a diagonal angle.
                let dw = w_body_rad - self.start_w_body_rad;
                if dw.x.hypot(dw.y) >= DODGE_SPIN_PLANE_MIN_ANGULAR_SPEED_RAD {
                    self.onset_pitch_axis_angle_degrees = Some(dw.y.atan2(dw.x.abs()).to_degrees());
                }
            }
            if (DODGE_AXIS_MID_START_SECONDS..=DODGE_AXIS_MID_END_SECONDS).contains(&elapsed) {
                if w_xy >= DODGE_SPIN_PLANE_MIN_ANGULAR_SPEED_RAD {
                    let ang = w_body_rad.y.atan2(w_body_rad.x.abs()).to_degrees();
                    self.sum_mid_pitch_axis_angle += ang * step_dt;
                    self.dt_mid_pitch_axis_angle += step_dt;
                    if elapsed >= DODGE_CANCEL_LATE_START_SECONDS {
                        self.sum_late_pitch_axis_angle += ang * step_dt;
                        self.dt_late_pitch_axis_angle += step_dt;
                    }
                }
                self.sum_yaw_activity += w_body_rad.z.abs() * step_dt;
                self.dt_yaw_activity += step_dt;
            }

            let roll_sign = self
                .dodge_torque
                .filter(|torque| torque.x.abs() > f32::EPSILON)
                .map(|torque| torque.x.signum());
            let signed_roll = match roll_sign {
                Some(sign) => w_body_rad.x * sign,
                None => w_body_rad.x,
            };
            self.integrated_roll_rad += signed_roll * step_dt;

            if (DODGE_CANCEL_EVAL_START_SECONDS..=DODGE_CANCEL_EVAL_END_SECONDS).contains(&elapsed)
                && w_mag > 0.25
            {
                let dom = match roll_sign {
                    Some(sign) => (w_body_rad.x * sign) / w_mag,
                    None => w_body_rad.x.abs() / w_mag,
                };
                self.sum_roll_dominance += dom * step_dt;
                self.dt_roll_dominance += step_dt;
            }

            if let Some(torque) = self.dodge_torque {
                if self.twin_seeded {
                    let (next_unc_q, next_unc_w) = step_dodge_state(
                        self.uncancelled_twin_rotation,
                        self.uncancelled_twin_w_body_rad,
                        torque,
                        0.0,
                        step_dt,
                    );
                    self.uncancelled_twin_rotation = next_unc_q;
                    self.uncancelled_twin_w_body_rad = next_unc_w;

                    let ideal_cancel = if elapsed >= DODGE_CANCEL_EVAL_START_SECONDS {
                        1.0
                    } else {
                        0.0
                    };
                    let (next_can_q, next_can_w) = step_dodge_state(
                        self.cancelled_twin_rotation,
                        self.cancelled_twin_w_body_rad,
                        torque,
                        ideal_cancel,
                        step_dt,
                    );
                    self.cancelled_twin_rotation = next_can_q;
                    self.cancelled_twin_w_body_rad = next_can_w;

                    let unc_forward = self.uncancelled_twin_rotation * glam::Vec3::X;
                    let can_forward = self.cancelled_twin_rotation * glam::Vec3::X;
                    let unc_fwd_err = forward.angle_between(unc_forward).to_degrees();
                    let can_fwd_err = forward.angle_between(can_forward).to_degrees();

                    self.twin_forward_divergence_degrees =
                        self.twin_forward_divergence_degrees.max(unc_fwd_err);
                    self.twin_orientation_divergence_degrees =
                        self.twin_orientation_divergence_degrees.max(
                            rotation
                                .angle_between(self.uncancelled_twin_rotation)
                                .to_degrees(),
                        );

                    if elapsed >= DODGE_TWIN_ERROR_START_SECONDS {
                        self.sum_uncancelled_twin_fwd_err += unc_fwd_err * step_dt;
                        self.sum_cancelled_twin_fwd_err += can_fwd_err * step_dt;
                        self.dt_twin_err += step_dt;
                    }
                }

                if torque.y.abs() > 0.15 {
                    let prev_w_for_step =
                        if self.prev_w_body_rad.length_squared() <= 1e-6 && elapsed <= 0.10 {
                            w_body_rad
                        } else {
                            self.prev_w_body_rad
                        };
                    let c_hat = infer_pitch_cancel(prev_w_for_step, w_body_rad, torque, step_dt);
                    if self.subframe_cancel_onset_seconds.is_none()
                        && (DODGE_SUBFRAME_CANCEL_MIN_ELAPSED_SECONDS
                            ..=DODGE_CANCEL_EVAL_END_SECONDS)
                            .contains(&elapsed)
                        && prev_w_for_step.length() >= 1.5
                        && c_hat >= DODGE_SUBFRAME_CANCEL_THRESHOLD
                    {
                        let interpolated = (elapsed - c_hat.clamp(0.0, 1.0) * step_dt).max(0.0);
                        self.subframe_cancel_onset_seconds = Some(interpolated);
                    }
                    if (DODGE_CANCEL_EVAL_START_SECONDS..=DODGE_CANCEL_EVAL_END_SECONDS)
                        .contains(&elapsed)
                    {
                        self.sum_pitch_cancel += c_hat * step_dt;
                        self.dt_pitch_cancel += step_dt;
                        if c_hat >= DODGE_CANCEL_ACTIVE_THRESHOLD {
                            self.cancel_duration_seconds += step_dt;
                            if self.cancel_onset_seconds.is_none() {
                                self.cancel_onset_seconds = Some(elapsed);
                            }
                        }
                    }
                    if (DODGE_CANCEL_LATE_START_SECONDS..=DODGE_CANCEL_EVAL_END_SECONDS)
                        .contains(&elapsed)
                    {
                        self.sum_late_pitch_cancel += c_hat * step_dt;
                        self.dt_late_pitch_cancel += step_dt;
                    }
                }
            }
        }

        self.prev_time = frame.time;
        self.prev_rotation = rotation;
        self.prev_w_body_rad = w_body_rad;
    }

    pub(crate) fn finish(self, rotation: Option<&DodgeRotation>) -> DodgePhysics {
        let mean_pitch_cancel = if self.dt_pitch_cancel > 0.0 {
            self.sum_pitch_cancel / self.dt_pitch_cancel
        } else {
            0.0
        };
        let late_pitch_cancel = if self.dt_late_pitch_cancel > 0.0 {
            self.sum_late_pitch_cancel / self.dt_late_pitch_cancel
        } else {
            0.0
        };
        let roll_axis_dominance = if self.dt_roll_dominance > 0.0 {
            self.sum_roll_dominance / self.dt_roll_dominance
        } else {
            0.0
        };
        let integrated_roll_degrees = if self
            .dodge_torque
            .is_some_and(|torque| torque.x.abs() > f32::EPSILON)
        {
            self.integrated_roll_rad.to_degrees()
        } else {
            self.integrated_roll_rad.abs().to_degrees()
        };
        let uncancelled_twin_forward_error_degrees = if self.dt_twin_err > 0.0 {
            self.sum_uncancelled_twin_fwd_err / self.dt_twin_err
        } else {
            0.0
        };
        let cancelled_twin_forward_error_degrees = if self.dt_twin_err > 0.0 {
            self.sum_cancelled_twin_fwd_err / self.dt_twin_err
        } else {
            0.0
        };
        let twin_err_sum =
            uncancelled_twin_forward_error_degrees + cancelled_twin_forward_error_degrees;
        let twin_cancel_preference = if twin_err_sum > 1.0 {
            (uncancelled_twin_forward_error_degrees - cancelled_twin_forward_error_degrees)
                / twin_err_sum
        } else {
            0.0
        };
        let onset_pitch_axis_angle_degrees = self.onset_pitch_axis_angle_degrees.unwrap_or(0.0);
        let mid_pitch_axis_angle_degrees = if self.dt_mid_pitch_axis_angle > 0.0 {
            self.sum_mid_pitch_axis_angle / self.dt_mid_pitch_axis_angle
        } else {
            0.0
        };
        let late_pitch_axis_angle_degrees = if self.dt_late_pitch_axis_angle > 0.0 {
            self.sum_late_pitch_axis_angle / self.dt_late_pitch_axis_angle
        } else {
            mid_pitch_axis_angle_degrees
        };
        let roll_axis_convergence_degrees = if self.onset_pitch_axis_angle_degrees.is_some()
            && self.dt_mid_pitch_axis_angle > 0.0
        {
            onset_pitch_axis_angle_degrees - mid_pitch_axis_angle_degrees
        } else {
            0.0
        };
        let air_control_yaw_activity_rad_per_sec = if self.dt_yaw_activity > 0.0 {
            self.sum_yaw_activity / self.dt_yaw_activity
        } else {
            0.0
        };
        let boost_alignment_efficiency = (self.boost_active_duration_seconds > 1e-4).then(|| {
            (self.sum_boost_alignment / self.boost_active_duration_seconds).clamp(0.0, 1.0)
        });
        let end_uprightness = (self.latest_airborne_rotation * glam::Vec3::Z).z;
        let end_forward_xy = (self.latest_airborne_rotation * glam::Vec3::X)
            .truncate()
            .normalize_or_zero();
        let end_target_xy = {
            let velocity_xy = self.latest_airborne_velocity.truncate();
            if velocity_xy.length() >= DODGE_MIN_TRAVEL_ALIGNMENT_SPEED {
                velocity_xy.normalize_or_zero()
            } else {
                self.start_heading_xy
            }
        };
        let end_heading_alignment_degrees = if end_forward_xy.length_squared() > f32::EPSILON
            && end_target_xy.length_squared() > f32::EPSILON
        {
            end_forward_xy
                .dot(end_target_xy)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees()
        } else {
            0.0
        };
        // Positive `DodgeTorque.x` pushes the car left (-Y) and rolls left, so
        // turning right (+Y) before takeoff is a counter-steer pre-turn.
        let flip_side_sign = self
            .dodge_torque
            .filter(|torque| torque.x.abs() > f32::EPSILON)
            .map(|torque| torque.x.signum())
            .or_else(|| {
                (self.integrated_roll_rad.abs() > 0.1).then(|| self.integrated_roll_rad.signum())
            })
            .unwrap_or(0.0);
        let pre_turn_angle_degrees = self.raw_pre_turn_right_degrees * flip_side_sign;

        let mut physics = DodgePhysics {
            window_end_time: self.latest_time,
            window_end_frame: self.latest_frame,
            start_position: self.start_position,
            end_position: self.end_position,
            start_speed: self.start_speed,
            max_speed: self.max_speed,
            forward_speed_gain: (self.max_forward_speed - self.start_forward_speed).max(0.0),
            forward_diagonal_score: self.dodge_torque.map(dodge_forward_diagonal_score),
            torque_pitch_angle_degrees: self.dodge_torque.map(dodge_torque_pitch_angle_degrees),
            stick_angle_off_forward_degrees: self
                .dodge_torque
                .map(dodge_stick_angle_off_forward_degrees),
            first_jump_to_dodge_seconds: self.first_jump_to_dodge_seconds,
            pre_turn_angle_degrees,
            mean_pitch_cancel,
            late_pitch_cancel,
            cancel_duration_seconds: self.cancel_duration_seconds,
            cancel_onset_seconds: self.cancel_onset_seconds,
            subframe_cancel_onset_seconds: self.subframe_cancel_onset_seconds,
            twin_forward_divergence_degrees: self.twin_forward_divergence_degrees,
            twin_orientation_divergence_degrees: self.twin_orientation_divergence_degrees,
            uncancelled_twin_forward_error_degrees,
            cancelled_twin_forward_error_degrees,
            twin_cancel_preference,
            onset_pitch_axis_angle_degrees,
            mid_pitch_axis_angle_degrees,
            late_pitch_axis_angle_degrees,
            roll_axis_convergence_degrees,
            air_control_yaw_activity_rad_per_sec,
            integrated_roll_degrees,
            roll_axis_dominance,
            max_forward_z: self.max_forward_z,
            min_travel_alignment: self.min_travel_alignment,
            ground_launch: self.ground_launch,
            max_height_during_dodge: self.max_height_during_dodge,
            early_landing_seconds: self.early_landing_seconds,
            boost_active_duration_seconds: self.boost_active_duration_seconds,
            boost_alignment_efficiency,
            reached_supersonic: self.max_speed >= RL_SUPERSONIC_SPEED,
            end_uprightness,
            end_heading_alignment_degrees,
            nose_scrape_detected: self.nose_scrape_detected,
            mechanic_kind: DodgeMechanicKind::Other,
        };
        physics.mechanic_kind = classify_dodge_mechanic(
            self.dodge_torque.map(|torque| torque.to_array()),
            rotation,
            &physics,
        );
        physics
    }
}

#[cfg(test)]
#[path = "dodge_physics_tests.rs"]
mod tests;
