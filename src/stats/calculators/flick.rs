use super::touch_state::carrying_car;
use super::*;

/// Ball gravity (Unreal units / s²) used to remove the gravitational component
/// when estimating the velocity change a touch imparted to the ball.
const BALL_GRAVITY_Z: f32 = -650.0;

/// How long after a flick-candidate touch the detector keeps measuring the
/// ball's velocity change. A flick's power is not delivered in the single frame
/// the touch is first detected: when a car carries/drags the ball through the
/// dodge (e.g. a 180 flick) the ball keeps accelerating for a few frames after
/// contact. Measuring the *peak* gravity-compensated impulse over this window —
/// instead of one frame — is what lets those flicks clear the impulse gate.
const FLICK_IMPULSE_WINDOW_SECONDS: f32 = 0.15;
/// When the touch a pending flick anchors to registers well before the dodge
/// (a carry contact, or a jump that pops the ball off the roof), the ball
/// must also gain the impulse threshold from just before the dodge: a dodge's
/// launch shows in the ball's velocity from about two 30 Hz replay samples
/// before the dodge byte, even when the touch event led the byte by up to
/// [`DODGE_ACTIVE_BYTE_LAG_TOLERANCE_SECONDS`]. Without this, a jump that pops
/// the ball followed by a dodge that misses it counted as a flick.
const FLICK_DODGE_IMPULSE_LEAD_SECONDS: f32 = 0.05;
/// How long after the dodge start the dodge-anchored impulse is measured.
/// Matches [`FLICK_MAX_DODGE_TO_TOUCH_SECONDS`] so late scoop launches near
/// the end of a dodge still land inside the dodge-anchored window.
const FLICK_DODGE_IMPULSE_WINDOW_SECONDS: f32 = 0.32;
/// Ball velocity history kept for dodge-anchored impulse measurement.
const FLICK_BALL_HISTORY_SECONDS: f32 = 1.0;
/// A touch-synthesized dodge start and the real start of the same dodge can be
/// this far apart; a car cannot begin a second dodge that soon.
const FLICK_SAME_DODGE_SECONDS: f32 = 0.5;

const FLICK_MAX_DODGE_TO_TOUCH_SECONDS: f32 = 0.32;
/// How far *before* the recorded dodge transition the flick contact may register.
/// The ball can start accelerating well before the dodge-active byte flips — the
/// launch touch has been observed up to ~0.23s ahead of the byte on downsampled
/// replays — so the touch that the pending flick anchors to sometimes precedes
/// the recorded dodge start. Allow a negative `time_since_dodge` down to the
/// shared dodge-byte lag tolerance rather than rejecting these as "touch before
/// dodge". See [`DODGE_ACTIVE_BYTE_LAG_TOLERANCE_SECONDS`].
const FLICK_DODGE_LEAD_TOLERANCE_SECONDS: f32 = DODGE_ACTIVE_BYTE_LAG_TOLERANCE_SECONDS;
/// How long a pending flick is kept alive waiting to be confirmed. Impulse is
/// only *measured* over [`FLICK_IMPULSE_WINDOW_SECONDS`], but the entry must
/// outlive that window so a dodge byte that replicates late (see
/// [`FLICK_DODGE_LEAD_TOLERANCE_SECONDS`]) can still attach to the launch touch
/// and emit the flick. Must be at least the impulse window.
const FLICK_PENDING_RETENTION_SECONDS: f32 = FLICK_DODGE_LEAD_TOLERANCE_SECONDS;
const _: () = assert!(FLICK_PENDING_RETENTION_SECONDS >= FLICK_IMPULSE_WINDOW_SECONDS);
const FLICK_MAX_CONTROL_TO_DODGE_SECONDS: f32 = 0.08;
const FLICK_MAX_SETUP_STALE_SECONDS: f32 = 0.35;
/// How long a control setup survives without a fresh control observation before
/// it is finished. A real carry/dribble lets the ball wobble in and out of the
/// tight control volume (the ball briefly exceeds the gap thresholds), so
/// finishing the setup on the first dropped frame fragments one ~0.5s carry into
/// sub-`FLICK_MIN_SETUP_SECONDS` pieces that never qualify. Bridging brief gaps
/// keeps the setup continuous while still ending it when the carry truly stops.
const FLICK_SETUP_GAP_GRACE_SECONDS: f32 = 0.12;
const FLICK_MIN_PENDING_DODGE_SETUP_SECONDS: f32 = 0.10;
const FLICK_MIN_SETUP_SECONDS: f32 = 0.20;
const FLICK_MIN_BALL_SPEED_CHANGE: f32 = 325.0;
const FLICK_MIN_CONFIDENCE: f32 = 0.55;
const FLICK_MAX_CONTROL_BALL_Z: f32 = 700.0;
/// Largest horizontal gap between car and ball during control, in ball radii.
const FLICK_MAX_CONTROL_HORIZONTAL_GAP_RADII: f32 = 1.7;
const FLICK_MIN_CONTROL_VERTICAL_GAP: f32 = 35.0;
const FLICK_MAX_CONTROL_VERTICAL_GAP: f32 = 280.0;
/// Carry evidence threshold: the *minimum* horizontal speed difference between
/// the ball and the car observed across a flick setup must fall at or below this
/// for the setup to count as a genuine carry/dribble. A real flick rides the
/// ball on the car, so at some point during the setup their horizontal
/// velocities track within tens of uu/s (observed minima ~24–46). A loose ball
/// the car is merely driving at keeps its own velocity, so the difference never
/// drops — its setup-minimum stays ~600+. Taking the minimum over the whole
/// setup (rather than gating per frame) keeps the high relative velocity at the
/// instant of the dodge from causing a false negative.
const FLICK_MAX_CARRY_REL_HORIZONTAL_SPEED: f32 = 300.0;
const FLICK_MIN_LOCAL_Z: f32 = 20.0;
const FLICK_MAX_LOCAL_X_BEHIND: f32 = 95.0;
const FLICK_MAX_LOCAL_X_FRONT: f32 = 210.0;
const FLICK_MAX_LOCAL_Y: f32 = 170.0;
const FLICK_MIN_IMPULSE_AWAY_ALIGNMENT: f32 = 0.15;
const FLICK_CHALLENGE_MIN_HORIZONTAL_IMPULSE: f32 = 900.0;
const FLICK_CHALLENGE_MAX_CAR_GAP: f32 = 220.0;
const FLICK_CHALLENGE_MIN_IMPULSE_ALIGNMENT: f32 = 0.7;
const FLICK_CHALLENGE_ALIGNMENT_MARGIN: f32 = 0.25;
const FLICK_COUNTER_TOUCH_WINDOW_SECONDS: f32 = 0.10;
const FLICK_COUNTER_TOUCH_MIN_IMPULSE_ALIGNMENT: f32 = 0.5;

/// A flick's kind is read purely from the dodge's rotation — the `dodge_torque`
/// axis, which is **car-relative** (the flip's rotation axis in the car's body
/// frame, decoded from controlled flips): its `y` component is
/// `dodge_forward_back` (>0 forward dodge, <0 backflip) and its `x` component is
/// `dodge_side` (signed left/right). Because the axis is a unit vector in that
/// plane, `dodge_forward_back² + dodge_side² ≈ 1`. No linear ball impulse, and
/// no velocity/heading, enter the classification.
///
/// The components are read **directly** off the car-relative torque. (An earlier
/// version decomposed it in a travel frame — dotting this car-relative vector
/// against the world velocity heading — which was a frame error that made the
/// classification depend on the car's world facing.)
///
/// Reverse flick: the dodge is sufficiently *backward* (a backflip), i.e.
/// `dodge_forward_back <= -REVERSE_FLICK_MIN_BACKWARD`. Calibrated from a pro
/// corpus (Mawkzy's 98 flicks across 42 rocket-sense replays): his
/// `dodge_forward_back` is bimodal — a backflip cluster from ≈-1.0 up to ≈-0.25,
/// then a sparse valley (only ~6 of 98 in -0.25..+0.1), then a forward cluster
/// above +0.1. `0.25` sits at the top edge of the backflip cluster / start of
/// the valley, so it captures pure backflips (back ≈ 1.0) and back-diagonal
/// "reverse 45s" (back ≈ 0.5-0.7, heavily side) without reaching into the
/// forward population. (Was 0.35, which sliced into the backflip cluster.)
const REVERSE_FLICK_MIN_BACKWARD: f32 = 0.25;
/// A reverse flick must also actually *rotate the car onto its side/back* — a
/// plain backflip (end-over-end, no roll) is a different mechanic. Gated on
/// `|underside_rotation|` (checked across touch, dodge onset, and pre-dodge).
/// Calibrated from the `reverse-flick-vs-backflip` controlled replay (reviewed
/// ground truth: no pre-goal dodge is a reverse flick, every post-goal dodge
/// is): the pre-goal backflips sit at `|rotation| ≈ 0.00-0.17` pre-dodge, the
/// post-goal reverse flicks at `≥ 0.27`. `0.2` separates them with margin.
const REVERSE_FLICK_MIN_UNDERSIDE_ROTATION: f32 = 0.2;
/// A reverse flick does not send the ball backward relative to the pre-dodge
/// travel heading. Because `launch_forward_alignment` measures the *impulse
/// delta* (`v_after - v_before`) rather than `v_after` itself, a sharp cutting
/// reverse 45° off a fast carry (redirecting a 1500+ uu/s dribble 30-45° across
/// a defender) has a near-perpendicular delta (`-0.09..+0.28`) even though the
/// resulting ball velocity is strongly forward. Allowing down to `-0.10` keeps
/// cutting reverse 45s while still rejecting backward deflections; plain
/// backflips are rejected primarily by `pre_dodge_setup_ok` and
/// [`REVERSE_FLICK_MAX_LAUNCH_VERTICAL_FRACTION`].
const REVERSE_FLICK_MIN_LAUNCH_FORWARD: f32 = -0.10;
/// Upper bound on the launch impulse's vertical fraction
/// (`impulse.z / |impulse|` = sin of launch elevation). High-arc reverse 45s
/// (lobbing a defender / shooting top-shelf) commonly launch up to ~45-48°
/// (`0.61-0.74`), whereas plain backflip vertical pops go nearly straight up
/// (`0.81-0.98`, 54-80°). `0.75` (~48.6°) keeps real match reverse 45s while
/// excluding vertical pops; pre-dodge car setup orientation (below) handles the
/// primary plain-backflip rejection.
const REVERSE_FLICK_MAX_LAUNCH_VERTICAL_FRACTION: f32 = 0.75;
/// Maximum backward alignment of the car's world-frame dodge direction with the
/// pre-dodge travel heading for a reverse flick. In a plain backflip (car
/// pointed along travel, `pre_dodge_yaw ≈ 0`), the dodge pushes straight
/// backward (`world_dodge_forward ≈ -0.92..-0.49`). In a reverse 45/90/180,
/// rotating the car before dodging turns the world-frame dodge sideways or
/// forward (`world_dodge_forward ≈ -0.33..+0.99`).
const REVERSE_FLICK_MAX_WORLD_BACKWARD: f32 = 0.35;
/// Minimum pre-dodge yaw off the travel heading (radians, ~15°) when the car
/// has not already rolled onto its side before the dodge (e.g. a flat-turned
/// 180 reverse flick). Paired with [`REVERSE_FLICK_MIN_PRE_DODGE_ROLL`].
const REVERSE_FLICK_MIN_PRE_DODGE_YAW_RADIANS: f32 = 15.0_f32.to_radians();
/// Minimum pre-dodge roll (`|-(pre_rot * Y).z|`) showing that the player
/// actively rolled into a reverse-45 setup before dodging.
const REVERSE_FLICK_MIN_PRE_DODGE_ROLL: f32 = 0.20;
/// A side flick's dodge is dominated by its sideways (roll) component.
const SIDE_FLICK_MIN_SIDE: f32 = 0.6;
/// A forward flick's dodge is sufficiently forward (front flip).
const FORWARD_FLICK_MIN_FORWARD: f32 = 0.35;
/// Minimum |dodge_side| (the dodge's sideways/roll component) to tag a flick's
/// handedness left/right; below it the flick is `center` (e.g. a pure 90).
const FLICK_DIRECTION_MIN_SIDE: f32 = 0.25;
/// Maps the signed `dodge_side` (already `= -torque.x`, so + means right) to the
/// right/left labels. Handedness was calibrated from the controlled-flip replay
/// (left runs read `torque.x > 0`, right runs `< 0`); flip this sign if visual
/// review shows it inverted — that replay's run order is the only ground truth so
/// far, not yet visually pinned.
const FLICK_DODGE_SIDE_RIGHT_SIGN: f32 = 1.0;

/// Maximum dodge-to-touch window for Musty and Breezi flicks. Because the car
/// starts inverted / nose-down behind the ball and sweeps ~120-180° through
/// the backflip before its hood/nose scoops the ball, contact can land slightly
/// later than on a flat ground flick.
const MUSTY_BREEZI_MAX_DODGE_TO_TOUCH_SECONDS: f32 = 0.42;
/// How long after dodge start a Musty or Breezi flick's scoop impulse is
/// measured.
const MUSTY_BREEZI_IMPULSE_WINDOW_SECONDS: f32 = 0.42;
/// Maximum 3D car-to-ball distance during an airborne Musty/Breezi setup.
const MUSTY_BREEZI_MAX_SETUP_DISTANCE: f32 = 460.0;
/// Grace period for brief distance gaps during an airborne Musty/Breezi setup.
const MUSTY_BREEZI_SETUP_GAP_GRACE_SECONDS: f32 = 0.25;
/// Maximum time between the end of an airborne escort setup and dodge onset.
const MUSTY_BREEZI_MAX_CONTROL_TO_DODGE_SECONDS: f32 = 0.25;
/// Rolling orientation history kept per player for Musty/Breezi spin detection.
const MUSTY_BREEZI_ROTATION_HISTORY_SECONDS: f32 = 1.25;
/// Car height below which the car is treated as grounded when bounding the
/// airborne rotation window prior to a Musty/Breezi dodge.
const MUSTY_BREEZI_GROUND_Z_THRESHOLD: f32 = 23.0;
/// Minimum backward dodge component for Musty and Breezi flicks (pure or
/// near-pure backflip).
const MUSTY_BREEZI_MIN_BACKWARD: f32 = 0.75;
/// The car must reach inverted (`up.z <= 0`) at some point during the airborne
/// setup before a Musty or Breezi backflip.
const MUSTY_BREEZI_MAX_MIN_UP_Z: f32 = 0.0;
/// Upper bound on `up.z` at dodge onset when the nose is pitched sharply down
/// past vertical (covers tornado-spinning Breezis mid-roll into the backflip).
const MUSTY_BREEZI_MAX_PRE_DODGE_UP_Z_PITCHED: f32 = 0.25;
/// Maximum pitch angle (degrees, negative = nose down) for the pitched-past-
/// vertical Musty/Breezi entry pose.
const MUSTY_BREEZI_MAX_PRE_DODGE_PITCH_DEGREES: f32 = -15.0;
/// Upper bound on `up.z` at dodge onset for a deeply inverted backward-facing
/// Musty (e.g., flip-reset Musty starting upside-down beneath the ball).
const MUSTY_BREEZI_MAX_PRE_DODGE_UP_Z_INVERTED: f32 = -0.35;
/// The car's horizontal forward axis must turn at least this backward relative
/// to pre-dodge travel during the setup.
const MUSTY_BREEZI_MAX_MIN_FWD_ALIGNMENT: f32 = -0.50;
/// Minimum forward launch alignment (along pre-dodge travel) for a Musty or
/// Breezi flick.
const MUSTY_BREEZI_MIN_LAUNCH_FORWARD: f32 = 0.40;
/// Upper bound on launch vertical fraction for Musty/Breezi scoops (higher
/// than reverse 45s because Musty scoops naturally loft the ball upward).
const MUSTY_BREEZI_MAX_LAUNCH_VERTICAL_FRACTION: f32 = 0.88;
/// Breezi flick tornado-spin thresholds: large simultaneous cumulative yaw and
/// roll plus strong roll into the backflip distinguish a Breezi from a plain
/// pitch-over Musty.
const BREEZI_MIN_CUMULATIVE_YAW_DEGREES: f32 = 150.0;
const BREEZI_MIN_CUMULATIVE_ROLL_DEGREES: f32 = 90.0;
const BREEZI_MIN_PEAK_ABS_ROLL: f32 = 0.80;
const BREEZI_MIN_PRE_DODGE_ABS_ROLL: f32 = 0.50;

/// The kind of flick detected, from the dodge direction (see
/// [`REVERSE_FLICK_MIN_BACKWARD`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlickKind {
    /// No clear dodge direction (e.g. missing dodge torque), or a dodge that is
    /// neither clearly forward, backward, nor sideways.
    Other,
    /// A front-flip flick: the dodge is forward.
    Forward,
    /// A reverse flick: the dodge is a backflip.
    Reverse,
    /// A side flick: the dodge is dominated by its sideways component.
    Side,
    /// A Musty flick: inverted / nose-down-past-vertical pitch-over into a
    /// backflip that scoops the ball forward.
    Musty,
    /// A Breezi flick: tornado spin (simultaneous air-roll + yaw) into a
    /// Musty-style backflip scoop.
    Breezi,
}

/// The handedness of a flick, from the dodge's own sideways component
/// (`dodge_side`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlickDirection {
    Center,
    Left,
    Right,
}

pub(crate) const FLICK_KIND_LABELS: [StatLabel; 6] = [
    StatLabel::new("kind", "other"),
    StatLabel::new("kind", "forward"),
    StatLabel::new("kind", "reverse"),
    StatLabel::new("kind", "side"),
    StatLabel::new("kind", "musty"),
    StatLabel::new("kind", "breezi"),
];

pub(crate) const FLICK_DIRECTION_LABELS: [StatLabel; 3] = [
    StatLabel::new("direction", "center"),
    StatLabel::new("direction", "left"),
    StatLabel::new("direction", "right"),
];

impl FlickKind {
    pub fn as_label_value(self) -> &'static str {
        match self {
            Self::Other => "other",
            Self::Forward => "forward",
            Self::Reverse => "reverse",
            Self::Side => "side",
            Self::Musty => "musty",
            Self::Breezi => "breezi",
        }
    }

    pub fn as_label(self) -> StatLabel {
        flick_kind_label(self.as_label_value())
    }
}

impl FlickDirection {
    pub fn as_label_value(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

pub(crate) fn flick_kind_label(value: &str) -> StatLabel {
    match value {
        "forward" => StatLabel::new("kind", "forward"),
        "reverse" => StatLabel::new("kind", "reverse"),
        "side" => StatLabel::new("kind", "side"),
        "musty" => StatLabel::new("kind", "musty"),
        "breezi" => StatLabel::new("kind", "breezi"),
        _ => StatLabel::new("kind", "other"),
    }
}

pub(crate) fn flick_direction_label(value: &str) -> StatLabel {
    match value {
        "left" => StatLabel::new("direction", "left"),
        "right" => StatLabel::new("direction", "right"),
        _ => StatLabel::new("direction", "center"),
    }
}

/// A dodge-powered touch following a short controlled carry setup.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FlickEvent {
    pub time: f32,
    pub frame: usize,
    pub sample_time: f32,
    pub sample_frame: usize,
    #[ts(as = "crate::interop::ts_bindings::RemoteIdTs")]
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_position: Option<[f32; 3]>,
    pub is_team_0: bool,
    pub dodge_time: f32,
    pub dodge_frame: usize,
    pub time_since_dodge: f32,
    pub setup_start_time: f32,
    pub setup_start_frame: usize,
    pub setup_duration: f32,
    pub setup_touch_count: u32,
    pub average_horizontal_gap: f32,
    pub average_vertical_gap: f32,
    pub ball_speed_change: f32,
    pub ball_impulse: [f32; 3],
    pub impulse_away_alignment: f32,
    pub vertical_impulse: f32,
    pub kind: String,
    pub direction: String,
    pub local_ball_position: [f32; 3],
    pub local_ball_impulse: [f32; 3],
    /// Dodge direction (car-relative): >0 forward dodge, <0 backflip.
    pub dodge_forward_back: f32,
    /// Dodge direction (car-relative): signed sideways component (+right, -left;
    /// the handedness source).
    pub dodge_side: f32,
    /// Raw car-relative dodge torque (the flip's rotation axis) `[x, y, z]`:
    /// `y` = forward/back, `x` = left/right, `z` ≈ 0 (nonzero only when the car
    /// is tilted). `dodge_forward_back`/`dodge_side` are its normalized 2D
    /// projection; this is the full raw signal. `None` on inputs that don't
    /// replicate dodge torque (e.g. the BakkesMod live path).
    pub dodge_torque: Option<[f32; 3]>,
    /// Signed horizontal angle (radians) from the car's facing to its velocity
    /// heading at the launch touch (projected to the x/y plane) — how far the
    /// car was turned off its line of travel. With the car-relative dodge
    /// direction this recovers the dodge direction relative to the run's motion.
    /// 0 when the car's speed or horizontal facing is too small to be meaningful.
    pub travel_offset_radians: f32,
    /// How forward the ball was launched: the ball's gravity-compensated launch
    /// impulse (horizontal) dotted with the run's travel heading at the touch,
    /// in the range -1 to 1. A high value means the ball was sent forward along
    /// the run (a real reverse or forward flick); a low or negative value means
    /// it was sent backward or sideways (e.g. a plain backflip, not a reverse
    /// flick). 0 when the speed or launch is degenerate.
    pub launch_forward_alignment: f32,
    /// How vertical the launch was: the fraction of the gravity-compensated launch
    /// impulse that points up (`impulse.z / |impulse|` = sin of the launch
    /// elevation). A reverse flick sends the ball forward and flat, so this is low
    /// (around 0.3-0.45); a plain backflip "flick" pops the ball nearly straight
    /// up, so this is high (above 0.8). This is the primary signal separating the
    /// two; gates the reverse classification.
    pub launch_vertical_fraction: f32,
    /// How far the car has rotated onto its side/back at the touch (its underside
    /// turned away from straight down): signed, positive when rolled to the car's
    /// right and negative to its left, magnitude about sin(roll angle) so values
    /// near 1 mean fully on its side. A reverse flick rolls the car (unlike a
    /// plain backflip); gates the reverse classification together with
    /// `launch_forward_alignment`.
    pub underside_rotation: f32,
    pub confidence: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct FlickControlObservation {
    horizontal_gap: f32,
    vertical_gap: f32,
    /// Horizontal speed difference between ball and car this frame, or `None`
    /// when velocity data is unavailable. See [`FLICK_MAX_CARRY_REL_HORIZONTAL_SPEED`].
    relative_horizontal_speed: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
struct ActiveFlickSetup {
    is_team_0: bool,
    restarted: bool,
    start_time: f32,
    start_frame: usize,
    last_time: f32,
    last_frame: usize,
    duration: f32,
    horizontal_gap_integral: f32,
    vertical_gap_integral: f32,
    touch_count: u32,
    /// Smallest ball-vs-car horizontal speed difference seen during a *non-dodge*
    /// frame of the setup, or `f32::INFINITY` if none. See
    /// [`FLICK_MAX_CARRY_REL_HORIZONTAL_SPEED`].
    min_relative_horizontal_speed: f32,
    /// Whether any frame of the setup carried ball+car velocity data. Lets the
    /// carry check stay lenient on replays without velocities while still
    /// rejecting a setup that *has* velocity data but no non-dodge carry.
    observed_velocity: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct FlickSetupSummary {
    is_team_0: bool,
    restarted: bool,
    start_time: f32,
    start_frame: usize,
    last_time: f32,
    last_frame: usize,
    duration: f32,
    average_horizontal_gap: f32,
    average_vertical_gap: f32,
    touch_count: u32,
    min_relative_horizontal_speed: f32,
    observed_velocity: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct OrientationSample {
    time: f32,
    z: f32,
    rotation: glam::Quat,
}

/// Airborne pre-dodge orientation summary used to identify Musty (inverted /
/// nose-down pitch-over) and Breezi (tornado spin into Musty backflip) flicks.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MustyBreeziSignals {
    pre_up_z: f32,
    pre_pitch_deg: f32,
    pre_fwd_dot_heading: f32,
    min_up_z: f32,
    min_fwd_dot_heading: f32,
    peak_abs_roll: f32,
    cum_roll_deg: f32,
    cum_yaw_deg: f32,
}

impl MustyBreeziSignals {
    fn pose_qualifies(self) -> bool {
        let inverted_entry = (self.pre_up_z <= MUSTY_BREEZI_MAX_PRE_DODGE_UP_Z_PITCHED
            && self.pre_pitch_deg <= MUSTY_BREEZI_MAX_PRE_DODGE_PITCH_DEGREES)
            || (self.pre_up_z <= MUSTY_BREEZI_MAX_PRE_DODGE_UP_Z_INVERTED
                && self.pre_fwd_dot_heading <= MUSTY_BREEZI_MAX_MIN_FWD_ALIGNMENT);
        self.min_up_z <= MUSTY_BREEZI_MAX_MIN_UP_Z
            && inverted_entry
            && self.min_fwd_dot_heading <= MUSTY_BREEZI_MAX_MIN_FWD_ALIGNMENT
    }

    fn is_breezi_spin(self, pre_dodge_roll: f32) -> bool {
        self.cum_yaw_deg >= BREEZI_MIN_CUMULATIVE_YAW_DEGREES
            && self.cum_roll_deg >= BREEZI_MIN_CUMULATIVE_ROLL_DEGREES
            && self.peak_abs_roll >= BREEZI_MIN_PEAK_ABS_ROLL
            && pre_dodge_roll.abs() >= BREEZI_MIN_PRE_DODGE_ABS_ROLL
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RecentDodgeStart {
    time: f32,
    frame: usize,
    setup: FlickSetupSummary,
    rotation_at_dodge: Option<glam::Quat>,
    /// Car rotation from the last non-dodge frame immediately preceding this
    /// dodge, before the dodge torque began spinning the car.
    pre_dodge_rotation: Option<glam::Quat>,
    /// Car linear velocity from the last non-dodge frame immediately preceding
    /// this dodge, before the dodge impulse braked or deflected the car.
    pre_dodge_velocity: Option<glam::Vec3>,
    /// Car-relative dodge torque (the flip's rotation axis) captured at the
    /// dodge: `y` = forward/back, `x` = left/right. `None` when the input did not
    /// replicate it. This is read directly — no travel/world frame needed.
    dodge_torque: Option<glam::Vec3>,
    /// Airborne rotation signals snapshotted at dodge onset for Musty/Breezi
    /// classification.
    musty_breezi: Option<MustyBreeziSignals>,
    /// True when this dodge start came from the relaxed airborne escort setup
    /// rather than a ground carry setup; only `Musty` / `Breezi` may emit.
    airborne_only: bool,
}

impl RecentDodgeStart {
    fn has_musty_breezi_pose(&self) -> bool {
        self.musty_breezi
            .is_some_and(MustyBreeziSignals::pose_qualifies)
    }
}

/// Pre-dodge car orientation and travel alignment used to distinguish a
/// reverse flick (car turned/rolled before a backward dodge so the flip
/// sweeps the ball forward) from a plain backflip (car pointed along travel
/// and braking backward).
#[derive(Debug, Clone, Copy, Default)]
struct ReverseSetupSignals {
    /// Horizontal angle (radians) from car facing to pre-dodge travel heading
    /// just before the dodge started.
    pre_dodge_travel_offset: f32,
    /// Car roll (`-(rot * Y).z`) just before the dodge started.
    pre_dodge_roll: f32,
    /// Car roll (`-(rot * Y).z`) at dodge onset.
    dodge_roll: f32,
    /// Pre-dodge car orientation and travel velocity, when observed prior to
    /// dodge onset.
    pre_dodge_pose: Option<(glam::Quat, glam::Vec3)>,
    /// Airborne pre-dodge rotation signals for Musty and Breezi classification.
    musty_breezi: Option<MustyBreeziSignals>,
}

/// A touch that looks like it could be a flick, kept alive for a short window so
/// the detector can watch the ball's full velocity change (see
/// [`FLICK_IMPULSE_WINDOW_SECONDS`]). `peak_impulse` is the largest
/// gravity-compensated change observed since just before the touch; `ball` and
/// `player` are snapshotted at the touch so the flick geometry is measured at
/// contact while its power is measured across the window.
#[derive(Debug, Clone)]
struct PendingFlick {
    touch_event: TouchEvent,
    sample_dt: f32,
    ball: BallFrameState,
    player: PlayerSample,
    /// Dodge start recorded by a genuine dodge-active transition, when present.
    real_dodge_start: Option<RecentDodgeStart>,
    /// Whether the touch was classified as a dodge contact downstream.
    classified_dodge: bool,
    /// Start of the impulse measurement: the time of the first touch in this
    /// contact episode. Equal to the touch time unless this pending superseded
    /// an earlier same-episode touch, in which case it inherits that touch's
    /// anchor so the measured impulse spans the whole episode (a dodge drags
    /// the ball across several frames; see [`FLICK_IMPULSE_WINDOW_SECONDS`]).
    measure_start_time: f32,
    /// Ball velocity in the frame just before the touch at `measure_start_time`.
    pre_velocity: glam::Vec3,
    peak_impulse: glam::Vec3,
    peak_magnitude: f32,
}

impl PartialEq for PendingFlick {
    fn eq(&self, other: &Self) -> bool {
        self.touch_event.touch_id == other.touch_event.touch_id
            && self.touch_event.player == other.touch_event.player
            && self.touch_event.frame == other.touch_event.frame
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ChallengedCarry {
    time: f32,
    setup: ActiveFlickSetup,
    pending: Option<PendingFlick>,
}

/// Detects flicks from ball/player state and touches.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlickCalculator {
    events: EventStream<FlickEvent>,
    active_setups: HashMap<PlayerId, ActiveFlickSetup>,
    recent_setups: HashMap<PlayerId, FlickSetupSummary>,
    /// Airborne escort setups for Musty and Breezi flicks whose car rotates
    /// upside-down / tornado-spins outside the upright carry box.
    airborne_setups: HashMap<PlayerId, ActiveFlickSetup>,
    recent_airborne_setups: HashMap<PlayerId, FlickSetupSummary>,
    recent_dodge_starts: HashMap<PlayerId, RecentDodgeStart>,
    pending_flicks: Vec<PendingFlick>,
    recent_touch_times: HashMap<PlayerId, f32>,
    challenged_carries: HashMap<PlayerId, ChallengedCarry>,
    interrupted_carries: HashMap<PlayerId, f32>,
    /// `(time, velocity)` ball samples over [`FLICK_BALL_HISTORY_SECONDS`].
    recent_ball_velocities: VecDeque<(f32, glam::Vec3)>,
    previous_dodge_active: HashMap<PlayerId, bool>,
    /// Last non-dodge `(rotation, velocity)` observed for each player, used to
    /// snapshot pre-dodge travel heading and setup orientation at dodge onset.
    previous_non_dodge_pose: HashMap<PlayerId, (glam::Quat, glam::Vec3)>,
    /// Rolling non-dodge orientation history per player for Musty/Breezi setup
    /// kinematics.
    recent_orientations: HashMap<PlayerId, VecDeque<OrientationSample>>,
    previous_ball_velocity: Option<glam::Vec3>,
    /// Frame of the dodge start behind the most recent flick emitted for each
    /// player, used to enforce one flick per dodge. Frame numbers are monotonic,
    /// so a stored frame never collides with a later dodge.
    last_emitted_dodge: HashMap<PlayerId, (usize, f32)>,
    ball: BallShape,
}

impl FlickCalculator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_ball_shape(&mut self, ball: BallShape) {
        self.ball = ball;
    }

    fn max_control_horizontal_gap(&self) -> f32 {
        self.ball.contact_radius() * FLICK_MAX_CONTROL_HORIZONTAL_GAP_RADII
    }

    pub fn events(&self) -> &[FlickEvent] {
        self.events.all()
    }

    pub(crate) fn events_changed(&self) -> bool {
        self.events.changed()
    }

    pub fn new_events(&self) -> &[FlickEvent] {
        self.events.new_events()
    }

    fn normalize_score(value: f32, min_value: f32, max_value: f32) -> f32 {
        if max_value <= min_value {
            return 0.0;
        }

        ((value - min_value) / (max_value - min_value)).clamp(0.0, 1.0)
    }

    /// Velocity change imparted to the ball between `reference_velocity` and
    /// `current_velocity`, with gravity over `elapsed` removed. With
    /// `elapsed == dt` and the previous frame's velocity this is the
    /// single-frame impulse; with a longer `elapsed` it measures the change
    /// accumulated across a flick's contact window.
    fn gravity_compensated_impulse(
        current_velocity: glam::Vec3,
        reference_velocity: glam::Vec3,
        elapsed: f32,
    ) -> glam::Vec3 {
        let expected_linear_delta = glam::Vec3::new(0.0, 0.0, BALL_GRAVITY_Z * elapsed.max(0.0));
        current_velocity - reference_velocity - expected_linear_delta
    }

    fn control_observation(
        &self,
        ball: &BallSample,
        player: &PlayerSample,
        controlling_player: Option<&PlayerId>,
    ) -> Option<FlickControlObservation> {
        if controlling_player != Some(&player.player_id) {
            return None;
        }

        let player_rigid_body = player.rigid_body.as_ref()?;
        let player_position = player.position()?;
        let ball_position = ball.position();
        if !(ball_carry_min_ball_z(&self.ball)..=FLICK_MAX_CONTROL_BALL_Z)
            .contains(&ball_position.z)
        {
            return None;
        }

        let horizontal_gap = player_position
            .truncate()
            .distance(ball_position.truncate());
        if horizontal_gap > self.max_control_horizontal_gap() {
            return None;
        }

        let vertical_gap = ball_position.z - player_position.z;
        if !(FLICK_MIN_CONTROL_VERTICAL_GAP..=FLICK_MAX_CONTROL_VERTICAL_GAP)
            .contains(&vertical_gap)
        {
            return None;
        }

        // How closely the ball tracks the car horizontally this frame. A real
        // flick is set up by a carry/dribble where the ball rides the car, so
        // this stays small; a loose ball the car is merely driving at keeps its
        // own velocity. `None` when velocity data is unavailable so the carry
        // check downstream stays lenient on such replays.
        let relative_horizontal_speed = match (
            ball.rigid_body.linear_velocity.as_ref().map(vec_to_glam),
            player.velocity(),
        ) {
            (Some(ball_velocity), Some(player_velocity)) => {
                Some((ball_velocity.truncate() - player_velocity.truncate()).length())
            }
            _ => None,
        };

        let local_ball_position =
            quat_to_glam(&player_rigid_body.rotation).inverse() * (ball_position - player_position);
        if local_ball_position.x < -FLICK_MAX_LOCAL_X_BEHIND
            || local_ball_position.x > FLICK_MAX_LOCAL_X_FRONT
            || local_ball_position.y.abs() > FLICK_MAX_LOCAL_Y
            || local_ball_position.z < FLICK_MIN_LOCAL_Z
        {
            return None;
        }

        Some(FlickControlObservation {
            horizontal_gap,
            vertical_gap,
            relative_horizontal_speed,
        })
    }

    fn setup_summary(setup: &ActiveFlickSetup) -> FlickSetupSummary {
        FlickSetupSummary {
            is_team_0: setup.is_team_0,
            restarted: setup.restarted,
            start_time: setup.start_time,
            start_frame: setup.start_frame,
            last_time: setup.last_time,
            last_frame: setup.last_frame,
            duration: setup.duration,
            average_horizontal_gap: setup.horizontal_gap_integral
                / setup.duration.max(f32::EPSILON),
            average_vertical_gap: setup.vertical_gap_integral / setup.duration.max(f32::EPSILON),
            touch_count: setup.touch_count,
            min_relative_horizontal_speed: setup.min_relative_horizontal_speed,
            observed_velocity: setup.observed_velocity,
        }
    }

    /// Whether a setup shows genuine carry/dribble evidence: at some non-dodge
    /// frame the ball tracked the car closely. Lenient when no velocity data was
    /// available at all (replays without velocities keep prior behavior), but a
    /// setup that *has* velocity data yet never shows a non-dodge carry — a car
    /// that drove into a loose ball while already dodging — is rejected. This is
    /// what separates a flick off a dribble from a dodge into a loose ball that
    /// merely passed through the control volume.
    fn setup_shows_carry(setup: &FlickSetupSummary) -> bool {
        !setup.observed_velocity
            || setup.min_relative_horizontal_speed <= FLICK_MAX_CARRY_REL_HORIZONTAL_SPEED
    }

    fn setup_qualifies(setup: &FlickSetupSummary) -> bool {
        setup.duration >= FLICK_MIN_SETUP_SECONDS
    }

    /// Ball-relative geometry of the touch, in the dodge reference frame. Returns
    /// `(local_ball_position, local_ball_impulse)`.
    fn local_ball_geometry(
        player_rotation: glam::Quat,
        rotation_at_dodge: Option<glam::Quat>,
        relative_ball_position: glam::Vec3,
        ball_impulse: glam::Vec3,
    ) -> (glam::Vec3, glam::Vec3) {
        let local_ball_position = player_rotation.inverse() * relative_ball_position;
        let impulse_reference_rotation = rotation_at_dodge.unwrap_or(player_rotation);
        let local_ball_impulse = impulse_reference_rotation.inverse() * ball_impulse;
        (local_ball_position, local_ball_impulse)
    }

    /// Classify the flick from the dodge's rotation axis — no ball impulse.
    ///
    /// `dodge_torque` is the flip's rotation axis in the **car's body frame**
    /// (decoded from controlled cancel-free flips, align 0.998 against the
    /// observed spin axis). Its two horizontal components map straight to the
    /// dodge the player input — no world/travel frame, because the torque is
    /// already car-relative:
    /// - `y` = `dodge_forward_back` (>0 forward dodge, <0 backflip),
    /// - `-x` = `dodge_side` (signed; +right, -left, see
    ///   [`FLICK_DODGE_SIDE_RIGHT_SIGN`]).
    ///
    /// (The earlier travel-frame decomposition — dotting this car-relative vector
    /// against the world velocity heading — was a frame error that made the
    /// result depend on which way the car faced in the world.)
    ///
    /// Because the axis is a unit vector in that plane,
    /// `dodge_forward_back² + dodge_side² ≈ 1`. A reverse flick is a sufficiently
    /// backward dodge that *also* rolled the car onto its side and launched the
    /// ball forward (so a plain backflip — which does neither — is not a reverse
    /// flick, see [`REVERSE_FLICK_MIN_LAUNCH_FORWARD`],
    /// [`REVERSE_FLICK_MAX_LAUNCH_VERTICAL_FRACTION`], and
    /// [`REVERSE_FLICK_MIN_UNDERSIDE_ROTATION`]); a side flick is
    /// sideways-dominant; a forward flick is forward. Returns
    /// `(kind, direction, dodge_forward_back, dodge_side)`.
    fn horizontal_travel_offset_radians(rotation: glam::Quat, velocity: glam::Vec3) -> f32 {
        let forward = (rotation * glam::Vec3::X).truncate();
        let heading = velocity.truncate();
        if forward.length() > 0.3 && heading.length() > 50.0 {
            let forward = forward.normalize();
            let heading = heading.normalize();
            (forward.x * heading.y - forward.y * heading.x).atan2(forward.dot(heading))
        } else {
            0.0
        }
    }

    fn classify_dodge(
        dodge_torque: Option<glam::Vec3>,
        launch_forward: f32,
        launch_vertical_fraction: f32,
        underside_rotation: f32,
        reverse_setup: ReverseSetupSignals,
    ) -> (FlickKind, FlickDirection, f32, f32) {
        let Some(torque) = dodge_torque else {
            return (FlickKind::Other, FlickDirection::Center, 0.0, 0.0);
        };
        let torque_horizontal = torque.truncate();
        if torque_horizontal.length_squared() <= f32::EPSILON {
            return (FlickKind::Other, FlickDirection::Center, 0.0, 0.0);
        }

        let t = torque_horizontal.normalize();
        // Car-relative axis: `y` is forward/back (+forward), `x` is the side the
        // car dodged toward (+left, -right, from the controlled-flip replay).
        // `dodge_side` negates `x` so that, like the rest of the codebase, a
        // positive value means *right*.
        let dodge_forward_back = t.y;
        let dodge_side = -t.x;
        let handed_side = dodge_side * FLICK_DODGE_SIDE_RIGHT_SIGN;

        let direction = if handed_side >= FLICK_DIRECTION_MIN_SIDE {
            FlickDirection::Right
        } else if handed_side <= -FLICK_DIRECTION_MIN_SIDE {
            FlickDirection::Left
        } else {
            FlickDirection::Center
        };

        let effective_underside_rotation = underside_rotation
            .abs()
            .max(reverse_setup.dodge_roll.abs())
            .max(reverse_setup.pre_dodge_roll.abs());
        let pre_dodge_setup_ok = match reverse_setup.pre_dodge_pose {
            Some((pre_rot, pre_vel)) => {
                let heading = pre_vel.truncate();
                let local_dodge_dir =
                    glam::Vec3::new(dodge_forward_back, dodge_side, 0.0).normalize_or_zero();
                let world_dodge_xy = (pre_rot * local_dodge_dir).truncate();
                let world_dodge_ok = if world_dodge_xy.length() > 0.25 && heading.length() > 50.0 {
                    world_dodge_xy.normalize().dot(heading.normalize())
                        >= -REVERSE_FLICK_MAX_WORLD_BACKWARD
                } else {
                    true
                };
                let pre_rotated = reverse_setup.pre_dodge_travel_offset.abs()
                    >= REVERSE_FLICK_MIN_PRE_DODGE_YAW_RADIANS
                    || reverse_setup.pre_dodge_roll.abs() >= REVERSE_FLICK_MIN_PRE_DODGE_ROLL;
                world_dodge_ok && pre_rotated
            }
            None => true,
        };

        let musty_breezi_kind = reverse_setup.musty_breezi.and_then(|signals| {
            if dodge_forward_back <= -MUSTY_BREEZI_MIN_BACKWARD
                && signals.pose_qualifies()
                && launch_forward >= MUSTY_BREEZI_MIN_LAUNCH_FORWARD
                && launch_vertical_fraction <= MUSTY_BREEZI_MAX_LAUNCH_VERTICAL_FRACTION
            {
                Some(if signals.is_breezi_spin(reverse_setup.pre_dodge_roll) {
                    FlickKind::Breezi
                } else {
                    FlickKind::Musty
                })
            } else {
                None
            }
        });

        let kind = if let Some(kind) = musty_breezi_kind {
            kind
        } else if dodge_forward_back <= -REVERSE_FLICK_MIN_BACKWARD
            && launch_forward >= REVERSE_FLICK_MIN_LAUNCH_FORWARD
            && launch_vertical_fraction <= REVERSE_FLICK_MAX_LAUNCH_VERTICAL_FRACTION
            && effective_underside_rotation >= REVERSE_FLICK_MIN_UNDERSIDE_ROTATION
            && pre_dodge_setup_ok
        {
            FlickKind::Reverse
        } else if dodge_side.abs() >= SIDE_FLICK_MIN_SIDE {
            FlickKind::Side
        } else if dodge_forward_back >= FORWARD_FLICK_MIN_FORWARD {
            FlickKind::Forward
        } else {
            FlickKind::Other
        };

        (kind, direction, dodge_forward_back, dodge_side)
    }

    fn store_recent_setup(&mut self, player_id: PlayerId, setup: FlickSetupSummary) {
        if Self::setup_qualifies(&setup) {
            self.recent_setups.insert(player_id, setup);
        }
    }

    fn finish_setup(&mut self, player_id: &PlayerId) {
        let Some(setup) = self.active_setups.remove(player_id) else {
            return;
        };
        self.store_recent_setup(player_id.clone(), Self::setup_summary(&setup));
    }

    fn recent_setup_for_player(
        &self,
        player_id: &PlayerId,
        current_time: f32,
    ) -> Option<FlickSetupSummary> {
        if let Some(active) = self.active_setups.get(player_id) {
            return Some(Self::setup_summary(active));
        }

        self.recent_setups
            .get(player_id)
            .filter(|setup| current_time - setup.last_time <= FLICK_MAX_SETUP_STALE_SECONDS)
            .cloned()
    }

    fn update_carry_challenges(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_events: &[TouchEvent],
    ) {
        self.recent_touch_times
            .retain(|_, time| frame.time - *time <= FLICK_SETUP_GAP_GRACE_SECONDS);
        for touch in touch_events {
            if let Some(player) = &touch.player {
                let time = self
                    .recent_touch_times
                    .entry(player.clone())
                    .or_insert(touch.time);
                *time = time.max(touch.time);
            }
        }
        let impulse =
            ball.velocity()
                .zip(self.previous_ball_velocity)
                .map(|(velocity, previous)| {
                    Self::gravity_compensated_impulse(velocity, previous, frame.dt)
                });
        let push_away_from = |player: &PlayerSample| {
            let offset = ball.position()? - player.position()?;
            Some(impulse?.normalize_or_zero().dot(offset.normalize_or_zero()))
        };

        self.challenged_carries
            .retain(|_, carry| frame.time - carry.time <= FLICK_COUNTER_TOUCH_WINDOW_SECONDS);
        self.interrupted_carries
            .retain(|_, time| frame.time - *time <= FLICK_MAX_SETUP_STALE_SECONDS);
        if impulse.is_some_and(|impulse| impulse.length() >= FLICK_MIN_BALL_SPEED_CHANGE) {
            for player in &players.players {
                let id = &player.player_id;
                let Some(carry) = self.challenged_carries.get(id) else {
                    continue;
                };
                // A distinct returning strike can still finish the carry.
                if touch_events
                    .iter()
                    .any(|touch| touch.player.as_ref() == Some(id) && touch.time > carry.time)
                    && push_away_from(player).is_some_and(|alignment| {
                        alignment >= FLICK_COUNTER_TOUCH_MIN_IMPULSE_ALIGNMENT
                    })
                {
                    let carry = self.challenged_carries.remove(id).unwrap();
                    self.interrupted_carries.remove(id);
                    self.active_setups.insert(id.clone(), carry.setup);
                    self.pending_flicks.extend(carry.pending);
                }
            }
        }

        let Some(impulse) = impulse else {
            return;
        };
        if impulse.truncate().length() < FLICK_CHALLENGE_MIN_HORIZONTAL_IMPULSE {
            return;
        }
        let Some(position) = ball.position() else {
            return;
        };
        let direction = impulse.normalize();
        let alignment = |offset: glam::Vec3| direction.dot(offset.normalize_or_zero());
        let contact_alignment = |player: &PlayerSample| {
            if !touch_events.iter().any(|touch| {
                touch.frame == frame.frame_number
                    && touch.player.as_ref() == Some(&player.player_id)
            }) {
                return None;
            }
            let normal =
                car_hitbox_contact_normal(position, player.rigid_body.as_ref()?, player.hitbox)?;
            Some(direction.dot(normal))
        };
        for carrier in &players.players {
            let id = &carrier.player_id;
            if carrier.dodge_active
                || self.challenged_carries.contains_key(id)
                || self.active_setups.get(id).is_none_or(|setup| {
                    setup.duration < FLICK_MIN_SETUP_SECONDS
                        || (setup.observed_velocity
                            && setup.min_relative_horizontal_speed
                                > FLICK_MAX_CARRY_REL_HORIZONTAL_SPEED)
                })
            {
                continue;
            }
            let Some(carrier_offset) = carrier
                .position()
                .map(|position_car| position - position_car)
            else {
                continue;
            };
            // A nearby car can knock the ball away before the carrier's dodge
            // byte changes. Break the setup when that car better fits the impulse.
            let carrier_alignment = alignment(carrier_offset);
            let challenged = players.players.iter().any(|challenger| {
                challenger.player_id != *id
                    && self.recent_touch_times.contains_key(&challenger.player_id)
                    && challenger.position().is_some_and(|challenger_position| {
                        let offset = position - challenger_position;
                        let challenger_alignment = alignment(offset);
                        if offset.length() > FLICK_CHALLENGE_MAX_CAR_GAP
                            || challenger_alignment < FLICK_CHALLENGE_MIN_IMPULSE_ALIGNMENT
                            || challenger_alignment <= carrier_alignment
                        {
                            return false;
                        }
                        if challenger_alignment - carrier_alignment
                            >= FLICK_CHALLENGE_ALIGNMENT_MARGIN
                        {
                            return true;
                        }
                        // For simultaneous touches, the two hitbox surfaces can
                        // distinguish a roof carry from the car striking the ball.
                        contact_alignment(carrier)
                            .zip(contact_alignment(challenger))
                            .is_some_and(|(carrier, challenger)| {
                                challenger >= FLICK_CHALLENGE_MIN_IMPULSE_ALIGNMENT
                                    && challenger - carrier >= FLICK_CHALLENGE_ALIGNMENT_MARGIN
                            })
                    })
            });
            if challenged && let Some(setup) = self.active_setups.remove(id) {
                let pending = self
                    .pending_flicks
                    .iter()
                    .position(|flick| &flick.player.player_id == id)
                    .map(|index| self.pending_flicks.remove(index));
                self.challenged_carries.insert(
                    id.clone(),
                    ChallengedCarry {
                        time: frame.time,
                        setup,
                        pending,
                    },
                );
                self.interrupted_carries.insert(id.clone(), frame.time);
                self.recent_setups.remove(id);
                self.recent_dodge_starts.remove(id);
            }
        }
    }

    fn update_control_setups(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_events: &[TouchEvent],
        controlling_player: Option<&PlayerId>,
    ) {
        let Some(ball) = ball.sample() else {
            let player_ids: Vec<_> = self.active_setups.keys().cloned().collect();
            for player_id in player_ids {
                self.finish_setup(&player_id);
            }
            return;
        };

        let recovered_carrier = (!self.interrupted_carries.is_empty())
            .then(|| carrying_car(&self.ball, &ball.rigid_body, players))
            .flatten()
            .map(|(id, _)| id);
        let mut observed_players = HashSet::default();
        for player in &players.players {
            let restarting = self.interrupted_carries.contains_key(&player.player_id);
            // A stable roof carry can resume before the next credited touch.
            let controlling_player =
                if restarting && recovered_carrier.as_ref() == Some(&player.player_id) {
                    recovered_carrier.as_ref()
                } else {
                    controlling_player
                };
            let Some(observation) = self.control_observation(ball, player, controlling_player)
            else {
                continue;
            };
            // Start a fresh carry once ball and car move together again.
            if restarting
                && (player.dodge_active
                    || observation
                        .relative_horizontal_speed
                        .is_none_or(|speed| speed > FLICK_MAX_CARRY_REL_HORIZONTAL_SPEED))
            {
                continue;
            }
            observed_players.insert(player.player_id.clone());
            let initial_dt = if restarting { 0.0 } else { frame.dt.max(0.0) };
            let setup = self
                .active_setups
                .entry(player.player_id.clone())
                .or_insert_with(|| ActiveFlickSetup {
                    is_team_0: player.is_team_0,
                    restarted: restarting,
                    start_time: (frame.time - initial_dt).max(0.0),
                    start_frame: frame.frame_number.saturating_sub(usize::from(!restarting)),
                    last_time: frame.time,
                    last_frame: frame.frame_number,
                    duration: initial_dt,
                    horizontal_gap_integral: observation.horizontal_gap * initial_dt,
                    vertical_gap_integral: observation.vertical_gap * initial_dt,
                    touch_count: 0,
                    min_relative_horizontal_speed: f32::INFINITY,
                    observed_velocity: false,
                });

            // Carry evidence is the dribble *before* the flick. Once the player
            // is dodging, the ball is being struck, and its post-contact velocity
            // can transiently align with the car — so only frames where the
            // player is not dodging count toward the carry minimum.
            if let Some(relative_horizontal_speed) = observation.relative_horizontal_speed {
                setup.observed_velocity = true;
                // Carry evidence is the dribble *before* the flick. Once the
                // player is dodging the ball is being struck, and its
                // post-contact velocity can transiently align with the car — so
                // only frames where the player is not dodging count toward the
                // carry minimum. A setup whose control frames are *all* during a
                // dodge (a car that drove into a loose ball while already
                // flicking) therefore shows no carry and is rejected below.
                if !player.dodge_active {
                    setup.min_relative_horizontal_speed = setup
                        .min_relative_horizontal_speed
                        .min(relative_horizontal_speed);
                }
            }

            if setup.last_frame != frame.frame_number {
                let elapsed = frame.time - setup.last_time;
                let dt = if restarting && elapsed <= FLICK_SETUP_GAP_GRACE_SECONDS {
                    elapsed.max(0.0)
                } else {
                    frame.dt.max(0.0)
                };
                setup.last_time = frame.time;
                setup.last_frame = frame.frame_number;
                setup.duration += dt;
                setup.horizontal_gap_integral += observation.horizontal_gap * dt;
                setup.vertical_gap_integral += observation.vertical_gap * dt;
            }
            if restarting && setup.duration >= FLICK_MIN_SETUP_SECONDS {
                self.interrupted_carries.remove(&player.player_id);
            }
        }

        for touch_event in touch_events {
            let Some(player_id) = touch_event.player.as_ref() else {
                continue;
            };
            if let Some(setup) = self.active_setups.get_mut(player_id) {
                setup.touch_count += 1;
            }
        }

        let active_ids: Vec<_> = self.active_setups.keys().cloned().collect();
        for player_id in active_ids {
            if observed_players.contains(&player_id) {
                continue;
            }
            // Keep the setup alive across brief observation gaps; only finish it
            // once the ball has been out of the control volume long enough that
            // the carry is genuinely over.
            let gap_elapsed = self
                .active_setups
                .get(&player_id)
                .map(|setup| frame.time - setup.last_time > FLICK_SETUP_GAP_GRACE_SECONDS)
                .unwrap_or(true);
            if gap_elapsed {
                self.finish_setup(&player_id);
            }
        }
    }

    fn finish_airborne_setup(&mut self, player_id: &PlayerId) {
        let Some(setup) = self.airborne_setups.remove(player_id) else {
            return;
        };
        let summary = Self::setup_summary(&setup);
        if Self::setup_qualifies(&summary) {
            self.recent_airborne_setups
                .insert(player_id.clone(), summary);
        }
    }

    fn recent_airborne_setup_for_player(
        &self,
        player_id: &PlayerId,
        current_time: f32,
    ) -> Option<FlickSetupSummary> {
        if let Some(active) = self.airborne_setups.get(player_id) {
            return Some(Self::setup_summary(active));
        }

        self.recent_airborne_setups
            .get(player_id)
            .filter(|setup| current_time - setup.last_time <= FLICK_MAX_SETUP_STALE_SECONDS)
            .cloned()
    }

    fn update_airborne_setups(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_events: &[TouchEvent],
        controlling_player: Option<&PlayerId>,
    ) {
        let Some(ball) = ball.sample() else {
            let player_ids: Vec<_> = self.airborne_setups.keys().cloned().collect();
            for player_id in player_ids {
                self.finish_airborne_setup(&player_id);
            }
            return;
        };

        let ball_position = ball.position();
        let ball_velocity = ball.rigid_body.linear_velocity.as_ref().map(vec_to_glam);
        let mut observed_players = HashSet::default();
        for player in &players.players {
            if controlling_player != Some(&player.player_id)
                || self.interrupted_carries.contains_key(&player.player_id)
            {
                continue;
            }
            let Some(player_position) = player.position() else {
                continue;
            };
            if ball_position.z < ball_carry_min_ball_z(&self.ball) {
                continue;
            }
            let distance = player_position.distance(ball_position);
            if distance > MUSTY_BREEZI_MAX_SETUP_DISTANCE {
                continue;
            }
            let horizontal_gap = player_position
                .truncate()
                .distance(ball_position.truncate());
            let vertical_gap = (ball_position.z - player_position.z).abs();
            let relative_horizontal_speed = ball_velocity
                .zip(player.velocity())
                .map(|(bv, pv)| (bv.truncate() - pv.truncate()).length());

            observed_players.insert(player.player_id.clone());
            let initial_dt = frame.dt.max(0.0);
            let setup = self
                .airborne_setups
                .entry(player.player_id.clone())
                .or_insert_with(|| ActiveFlickSetup {
                    is_team_0: player.is_team_0,
                    restarted: false,
                    start_time: (frame.time - initial_dt).max(0.0),
                    start_frame: frame.frame_number.saturating_sub(1),
                    last_time: frame.time,
                    last_frame: frame.frame_number,
                    duration: initial_dt,
                    horizontal_gap_integral: horizontal_gap * initial_dt,
                    vertical_gap_integral: vertical_gap * initial_dt,
                    touch_count: 0,
                    min_relative_horizontal_speed: f32::INFINITY,
                    observed_velocity: false,
                });

            if let Some(relative_horizontal_speed) = relative_horizontal_speed {
                setup.observed_velocity = true;
                if !player.dodge_active {
                    setup.min_relative_horizontal_speed = setup
                        .min_relative_horizontal_speed
                        .min(relative_horizontal_speed);
                }
            }

            if setup.last_frame != frame.frame_number {
                let dt = frame.dt.max(0.0);
                setup.last_time = frame.time;
                setup.last_frame = frame.frame_number;
                setup.duration += dt;
                setup.horizontal_gap_integral += horizontal_gap * dt;
                setup.vertical_gap_integral += vertical_gap * dt;
            }
        }

        for touch_event in touch_events {
            let Some(player_id) = touch_event.player.as_ref() else {
                continue;
            };
            if let Some(setup) = self.airborne_setups.get_mut(player_id) {
                setup.touch_count += 1;
            }
        }

        let active_ids: Vec<_> = self.airborne_setups.keys().cloned().collect();
        for player_id in active_ids {
            if observed_players.contains(&player_id) {
                continue;
            }
            let gap_elapsed = self
                .airborne_setups
                .get(&player_id)
                .map(|setup| frame.time - setup.last_time > MUSTY_BREEZI_SETUP_GAP_GRACE_SECONDS)
                .unwrap_or(true);
            if gap_elapsed {
                self.finish_airborne_setup(&player_id);
            }
        }
    }

    fn musty_breezi_signals(
        &self,
        player_id: &PlayerId,
        dodge_time: f32,
        pre_dodge_pose: Option<(glam::Quat, glam::Vec3)>,
    ) -> Option<MustyBreeziSignals> {
        let (pre_rot, pre_vel) = pre_dodge_pose?;
        let heading = pre_vel.truncate();
        if heading.length() <= 50.0 {
            return None;
        }
        let heading = heading.normalize();
        let pre_up_z = (pre_rot * glam::Vec3::Z).z;
        let pre_fwd = pre_rot * glam::Vec3::X;
        let pre_pitch_deg = pre_fwd.z.clamp(-1.0, 1.0).asin().to_degrees();
        let pre_fwd_xy = pre_fwd.truncate();
        let pre_fwd_dot_heading = if pre_fwd_xy.length() > 0.1 {
            pre_fwd_xy.normalize().dot(heading)
        } else {
            0.0
        };

        let mut min_up_z = pre_up_z;
        let mut min_fwd_dot_heading = pre_fwd_dot_heading;
        let mut peak_abs_roll = (pre_rot * glam::Vec3::Y).z.abs();
        let mut cum_roll_deg = 0.0_f32;
        let mut cum_yaw_deg = 0.0_f32;

        if let Some(history) = self.recent_orientations.get(player_id) {
            // Walk back from dodge onset to the takeoff (first grounded sample)
            // or up to MUSTY_BREEZI_ROTATION_HISTORY_SECONDS.
            let mut window: Vec<OrientationSample> = Vec::new();
            let mut seen_airborne = false;
            for sample in history.iter().rev() {
                if dodge_time - sample.time > MUSTY_BREEZI_ROTATION_HISTORY_SECONDS {
                    break;
                }
                window.push(*sample);
                if sample.z >= MUSTY_BREEZI_GROUND_Z_THRESHOLD {
                    seen_airborne = true;
                } else if seen_airborne {
                    break;
                }
            }
            window.reverse();

            let mut prev_rot: Option<glam::Quat> = None;
            for sample in &window {
                let r = sample.rotation;
                min_up_z = min_up_z.min((r * glam::Vec3::Z).z);
                peak_abs_roll = peak_abs_roll.max((r * glam::Vec3::Y).z.abs());
                let fwd_xy = (r * glam::Vec3::X).truncate();
                if fwd_xy.length() > 0.1 {
                    min_fwd_dot_heading = min_fwd_dot_heading.min(fwd_xy.normalize().dot(heading));
                }
                if let Some(pr) = prev_rot {
                    let dq = pr.inverse() * r;
                    let (axis, angle) = dq.to_axis_angle();
                    let (angle_deg, sign) = if angle > std::f32::consts::PI {
                        ((2.0 * std::f32::consts::PI - angle).to_degrees(), -1.0)
                    } else {
                        (angle.to_degrees(), 1.0)
                    };
                    let delta = axis * (angle_deg * sign);
                    cum_roll_deg += delta.x.abs();
                    cum_yaw_deg += delta.z.abs();
                }
                prev_rot = Some(r);
            }
        }

        Some(MustyBreeziSignals {
            pre_up_z,
            pre_pitch_deg,
            pre_fwd_dot_heading,
            min_up_z,
            min_fwd_dot_heading,
            peak_abs_roll,
            cum_roll_deg,
            cum_yaw_deg,
        })
    }

    fn track_dodge_starts(&mut self, frame: &FrameInfo, players: &PlayerFrameState) {
        for player in &players.players {
            let was_dodge_active = self
                .previous_dodge_active
                .insert(player.player_id.clone(), player.dodge_active)
                .unwrap_or(false);
            if !player.dodge_active {
                if let (Some(rigid_body), Some(velocity)) =
                    (player.rigid_body.as_ref(), player.velocity())
                {
                    let rotation = quat_to_glam(&rigid_body.rotation);
                    self.previous_non_dodge_pose
                        .insert(player.player_id.clone(), (rotation, velocity));
                    let history = self
                        .recent_orientations
                        .entry(player.player_id.clone())
                        .or_default();
                    history.push_back(OrientationSample {
                        time: frame.time,
                        z: rigid_body.location.z,
                        rotation,
                    });
                    while history.front().is_some_and(|sample| {
                        frame.time - sample.time > MUSTY_BREEZI_ROTATION_HISTORY_SECONDS
                    }) {
                        history.pop_front();
                    }
                }
                continue;
            }
            if was_dodge_active {
                // Backfill dodge_torque if it replicated a frame after dodge_active.
                if let Some(torque) = player.dodge_torque
                    && let Some(recent) = self.recent_dodge_starts.get_mut(&player.player_id)
                    && recent.dodge_torque.is_none()
                {
                    recent.dodge_torque = Some(torque);
                }
                continue;
            }

            let pre_dodge_pose = self.previous_non_dodge_pose.get(&player.player_id).copied();
            let musty_breezi =
                self.musty_breezi_signals(&player.player_id, frame.time, pre_dodge_pose);

            let ground_setup = self
                .recent_setup_for_player(&player.player_id, frame.time)
                .filter(|setup| {
                    Self::setup_qualifies(setup)
                        && Self::setup_shows_carry(setup)
                        && frame.time - setup.last_time <= FLICK_MAX_CONTROL_TO_DODGE_SECONDS
                });

            let (setup, airborne_only) = if let Some(setup) = ground_setup {
                (setup, false)
            } else if musty_breezi.is_some_and(MustyBreeziSignals::pose_qualifies) {
                let Some(airborne) = self
                    .recent_airborne_setup_for_player(&player.player_id, frame.time)
                    .filter(|setup| {
                        Self::setup_qualifies(setup)
                            && Self::setup_shows_carry(setup)
                            && frame.time - setup.last_time
                                <= MUSTY_BREEZI_MAX_CONTROL_TO_DODGE_SECONDS
                    })
                else {
                    continue;
                };
                (airborne, true)
            } else {
                continue;
            };

            self.recent_dodge_starts.insert(
                player.player_id.clone(),
                Self::dodge_start(
                    frame.time,
                    frame.frame_number,
                    setup,
                    player,
                    pre_dodge_pose,
                    musty_breezi,
                    airborne_only,
                ),
            );
        }
    }

    /// Build a [`RecentDodgeStart`] from the player's state at the dodge,
    /// snapshotting the dodge reference rotation, pre-dodge pose/velocity,
    /// and the car-relative dodge torque.
    fn dodge_start(
        time: f32,
        frame: usize,
        setup: FlickSetupSummary,
        player: &PlayerSample,
        pre_dodge_pose: Option<(glam::Quat, glam::Vec3)>,
        musty_breezi: Option<MustyBreeziSignals>,
        airborne_only: bool,
    ) -> RecentDodgeStart {
        RecentDodgeStart {
            time,
            frame,
            setup,
            rotation_at_dodge: player
                .rigid_body
                .as_ref()
                .map(|rigid_body| quat_to_glam(&rigid_body.rotation)),
            pre_dodge_rotation: pre_dodge_pose.map(|(rotation, _)| rotation),
            pre_dodge_velocity: pre_dodge_pose.map(|(_, velocity)| velocity),
            dodge_torque: player.dodge_torque,
            musty_breezi,
            airborne_only,
        }
    }

    fn prune_recent_state(&mut self, current_time: f32) {
        self.recent_setups
            .retain(|_, setup| current_time - setup.last_time <= FLICK_MAX_SETUP_STALE_SECONDS);
        self.recent_airborne_setups
            .retain(|_, setup| current_time - setup.last_time <= FLICK_MAX_SETUP_STALE_SECONDS);
        self.recent_dodge_starts.retain(|_, dodge| {
            let max_window = if dodge.has_musty_breezi_pose() || dodge.airborne_only {
                MUSTY_BREEZI_MAX_DODGE_TO_TOUCH_SECONDS
            } else {
                FLICK_MAX_DODGE_TO_TOUCH_SECONDS
            };
            current_time - dodge.time <= max_window
        });
    }

    fn candidate_event(
        &self,
        ball: &BallFrameState,
        player: &PlayerSample,
        touch_event: &TouchEvent,
        dodge_start: &RecentDodgeStart,
        ball_impulse: glam::Vec3,
        sample_dt: f32,
    ) -> Option<FlickEvent> {
        let ball = ball.sample()?;
        let player_rigid_body = player.rigid_body.as_ref()?;
        let player_position = player.position()?;
        let time_since_dodge = touch_event.time - dodge_start.time;
        let max_dodge_to_touch = if dodge_start.has_musty_breezi_pose() || dodge_start.airborne_only
        {
            MUSTY_BREEZI_MAX_DODGE_TO_TOUCH_SECONDS
        } else {
            FLICK_MAX_DODGE_TO_TOUCH_SECONDS
        };
        if !(-FLICK_DODGE_LEAD_TOLERANCE_SECONDS..=max_dodge_to_touch).contains(&time_since_dodge) {
            return None;
        }

        let ball_speed_change = ball_impulse.length();
        if ball_speed_change < FLICK_MIN_BALL_SPEED_CHANGE {
            return None;
        }

        let to_ball = (ball.position() - player_position).normalize_or_zero();
        let impulse_direction = ball_impulse.normalize_or_zero();
        if to_ball.length_squared() <= f32::EPSILON
            || impulse_direction.length_squared() <= f32::EPSILON
        {
            return None;
        }

        let impulse_away_alignment = impulse_direction.dot(to_ball);
        if impulse_away_alignment < FLICK_MIN_IMPULSE_AWAY_ALIGNMENT {
            return None;
        }

        let vertical_impulse = ball_impulse.z.max(0.0);
        let player_rotation = quat_to_glam(&player_rigid_body.rotation);
        let (local_ball_position, local_ball_impulse) = Self::local_ball_geometry(
            player_rotation,
            dodge_start.rotation_at_dodge,
            ball.position() - player_position,
            ball_impulse,
        );
        // Measure travel offset and forward launch alignment against the
        // pre-dodge travel heading (when available) so a backflip's braking
        // impulse does not flip the reference velocity backward.
        let run_velocity = dodge_start.pre_dodge_velocity.or_else(|| player.velocity());
        let travel_offset_radians = run_velocity
            .map(|velocity| Self::horizontal_travel_offset_radians(player_rotation, velocity))
            .unwrap_or(0.0);
        // How forward the ball was launched, along the run's travel heading
        // (x/y). Distinguishes a reverse flick (ball thrown forward) from a plain
        // backflip (ball not thrown forward); gates the reverse classification.
        let launch_forward_alignment = run_velocity
            .map(|velocity| {
                let launch = ball_impulse.truncate();
                let heading = velocity.truncate();
                if launch.length() > f32::EPSILON && heading.length() > 50.0 {
                    launch.normalize().dot(heading.normalize())
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);
        // How vertical the launch was: the fraction of the launch impulse that is
        // upward (sin of the launch elevation). A reverse flick sends the ball
        // forward and flat (low); a plain backflip pops it up (high).
        let launch_vertical_fraction = {
            let mag = ball_impulse.length();
            if mag > f32::EPSILON {
                ball_impulse.z / mag
            } else {
                0.0
            }
        };
        // How far the car has rotated onto its side/back at the touch: + = rolled
        // to its right (right axis dips below horizontal), magnitude ~sin(roll).
        // When the touch preceded the dodge byte (`time_since_dodge < 0`), use
        // the dodge-onset rotation when available so pre-roll jump touches do not
        // mask the car's roll at the dodge.
        let underside_rotation = if time_since_dodge < 0.0 {
            -(dodge_start.rotation_at_dodge.unwrap_or(player_rotation) * glam::Vec3::Y).z
        } else {
            -(player_rotation * glam::Vec3::Y).z
        };
        let pre_dodge_pose = dodge_start
            .pre_dodge_rotation
            .zip(dodge_start.pre_dodge_velocity);
        let reverse_setup = ReverseSetupSignals {
            pre_dodge_travel_offset: pre_dodge_pose
                .map(|(rotation, velocity)| {
                    Self::horizontal_travel_offset_radians(rotation, velocity)
                })
                .unwrap_or(0.0),
            pre_dodge_roll: dodge_start
                .pre_dodge_rotation
                .map(|rotation| -(rotation * glam::Vec3::Y).z)
                .unwrap_or(0.0),
            dodge_roll: dodge_start
                .rotation_at_dodge
                .map(|rotation| -(rotation * glam::Vec3::Y).z)
                .unwrap_or(0.0),
            pre_dodge_pose,
            musty_breezi: dodge_start.musty_breezi,
        };
        let (kind, direction, dodge_forward_back, dodge_side) = Self::classify_dodge(
            dodge_start.dodge_torque,
            launch_forward_alignment,
            launch_vertical_fraction,
            underside_rotation,
            reverse_setup,
        );
        let is_musty_or_breezi = matches!(kind, FlickKind::Musty | FlickKind::Breezi);
        if dodge_start.airborne_only && !is_musty_or_breezi {
            return None;
        }
        let setup = &dodge_start.setup;
        // The contact can fall anywhere within the submitted sample interval.
        let timing_uncertainty = if setup.restarted {
            sample_dt.clamp(0.0, 1.0 / 30.0)
        } else {
            0.0
        };
        let timing_score =
            1.0 - ((time_since_dodge - timing_uncertainty) / max_dodge_to_touch).clamp(0.0, 1.0);
        let setup_duration_score =
            Self::normalize_score(setup.duration, FLICK_MIN_SETUP_SECONDS, 0.75);
        let horizontal_gap_scale = if is_musty_or_breezi {
            MUSTY_BREEZI_MAX_SETUP_DISTANCE
        } else {
            self.max_control_horizontal_gap()
        };
        let vertical_gap_scale = if is_musty_or_breezi {
            MUSTY_BREEZI_MAX_SETUP_DISTANCE
        } else {
            FLICK_MAX_CONTROL_VERTICAL_GAP
        };
        let horizontal_control_score =
            1.0 - (setup.average_horizontal_gap / horizontal_gap_scale).clamp(0.0, 1.0);
        let vertical_control_score =
            1.0 - ((setup.average_vertical_gap - 110.0).abs() / vertical_gap_scale).clamp(0.0, 1.0);
        let impulse_score =
            Self::normalize_score(ball_speed_change, FLICK_MIN_BALL_SPEED_CHANGE, 1450.0);
        let away_score = Self::normalize_score(
            impulse_away_alignment,
            FLICK_MIN_IMPULSE_AWAY_ALIGNMENT,
            0.85,
        );
        let vertical_score = Self::normalize_score(vertical_impulse, 100.0, 750.0);

        let confidence = 0.16 * timing_score
            + 0.19 * setup_duration_score
            + 0.12 * horizontal_control_score
            + 0.10 * vertical_control_score
            + 0.22 * impulse_score
            + 0.15 * away_score
            + 0.06 * vertical_score;
        if confidence < FLICK_MIN_CONFIDENCE {
            return None;
        }

        Some(FlickEvent {
            time: touch_event.time,
            frame: touch_event.frame,
            sample_time: touch_event.time,
            sample_frame: touch_event.frame,
            player: player.player_id.clone(),
            player_position: Some(player_position.to_array()),
            is_team_0: player.is_team_0,
            dodge_time: dodge_start.time,
            dodge_frame: dodge_start.frame,
            time_since_dodge,
            setup_start_time: setup.start_time,
            setup_start_frame: setup.start_frame,
            setup_duration: setup.duration,
            setup_touch_count: setup.touch_count,
            average_horizontal_gap: setup.average_horizontal_gap,
            average_vertical_gap: setup.average_vertical_gap,
            ball_speed_change,
            ball_impulse: ball_impulse.to_array(),
            impulse_away_alignment,
            vertical_impulse,
            kind: kind.as_label_value().to_owned(),
            direction: direction.as_label_value().to_owned(),
            local_ball_position: local_ball_position.to_array(),
            local_ball_impulse: local_ball_impulse.to_array(),
            dodge_forward_back,
            dodge_side,
            dodge_torque: dodge_start.dodge_torque.map(|torque| torque.to_array()),
            travel_offset_radians,
            launch_forward_alignment,
            launch_vertical_fraction,
            underside_rotation,
            confidence,
        })
    }

    fn apply_event(&mut self, frame: &FrameInfo, mut event: FlickEvent) {
        event.sample_time = frame.time;
        event.sample_frame = frame.frame_number;
        self.events.push(event);
    }

    fn dodge_start_for_touch(&self, player: &PlayerSample) -> Option<RecentDodgeStart> {
        if let Some(dodge_start) = self.recent_dodge_starts.get(&player.player_id) {
            return Some(dodge_start.clone());
        }
        None
    }

    fn classified_as_dodge_touch(
        touch_event: &TouchEvent,
        touch_classification_events: &[TouchClassificationEvent],
    ) -> bool {
        let Some(touch_player) = touch_event.player.as_ref() else {
            return false;
        };
        touch_classification_events.iter().any(|event| {
            let same_touch = match (event.touch_id, touch_event.touch_id) {
                (Some(event_id), Some(touch_id)) => event_id == touch_id,
                _ => event.player == *touch_player && event.frame == touch_event.frame,
            };
            same_touch && event.has_tag("dodge_state", "dodge")
        })
    }

    fn pending_dodge_start_for_touch(
        &self,
        player: &PlayerSample,
        touch_event: &TouchEvent,
    ) -> Option<RecentDodgeStart> {
        if self.interrupted_carries.contains_key(&player.player_id) {
            return None;
        }
        let setup = self.recent_setup_for_player(&player.player_id, touch_event.time)?;
        if setup.duration < FLICK_MIN_PENDING_DODGE_SETUP_SECONDS {
            return None;
        }
        if !Self::setup_shows_carry(&setup) {
            return None;
        }
        let pre_dodge_pose = self.previous_non_dodge_pose.get(&player.player_id).copied();
        let musty_breezi =
            self.musty_breezi_signals(&player.player_id, touch_event.time, pre_dodge_pose);
        Some(Self::dodge_start(
            touch_event.time,
            touch_event.frame,
            setup,
            player,
            pre_dodge_pose,
            musty_breezi,
            false,
        ))
    }

    /// Open (or refresh) a pending flick for a touch by a player who has a
    /// recent control setup (i.e. was dribbling/carrying). The pending entry is
    /// what lets the detector watch the ball's velocity change across the
    /// [`FLICK_IMPULSE_WINDOW_SECONDS`] window rather than only at the touch
    /// frame.
    fn store_pending_flick(
        &mut self,
        ball: &BallFrameState,
        player: &PlayerSample,
        touch_event: &TouchEvent,
        pre_velocity: glam::Vec3,
        sample_dt: f32,
    ) {
        let already_tracked = self.pending_flicks.iter().any(|pending| {
            pending.touch_event.touch_id == touch_event.touch_id
                && pending.touch_event.player == touch_event.player
                && pending.touch_event.frame == touch_event.frame
        });
        if already_tracked {
            // Same touch reappearing on a later frame: keep accumulating into
            // its existing window rather than resetting it.
            return;
        }
        // Require at least the loose pending-setup threshold (or an active
        // Musty/Breezi dodge start from an airborne escort setup); the stricter
        // dodge/confidence gates are enforced when the window resolves.
        let has_setup = self
            .recent_setup_for_player(&player.player_id, touch_event.time)
            .is_some_and(|setup| setup.duration >= FLICK_MIN_PENDING_DODGE_SETUP_SECONDS)
            || self
                .recent_dodge_starts
                .get(&player.player_id)
                .is_some_and(|dodge| dodge.has_musty_breezi_pose() || dodge.airborne_only);
        if !has_setup {
            return;
        }
        // One flick per dodge: a newer touch by the same player supersedes its
        // earlier window so a single dribble cannot emit multiple flicks when
        // its control touches fall within one impulse window of each other.
        // A still-live pending being superseded is the same contact episode —
        // it can only exist within the short retention window, and the touch
        // rate limit only lets a same-player pair through that fast when a
        // dodge-powered launch follows a passive contact. The new pending
        // inherits the earlier measurement anchor instead of resetting it, so
        // the launch impulse already delivered before this touch stays in the
        // measured peak.
        let inherited_measurement = self
            .pending_flicks
            .iter()
            .find(|pending| {
                pending.player.player_id == player.player_id
                    && touch_event.time >= pending.touch_event.time
            })
            .map(|pending| {
                (
                    pending.measure_start_time,
                    pending.pre_velocity,
                    pending.peak_impulse,
                    pending.peak_magnitude,
                )
            });
        self.pending_flicks
            .retain(|pending| pending.player.player_id != player.player_id);
        let (measure_start_time, pre_velocity, peak_impulse, peak_magnitude) =
            inherited_measurement.unwrap_or((
                touch_event.time,
                pre_velocity,
                glam::Vec3::ZERO,
                0.0,
            ));
        self.pending_flicks.push(PendingFlick {
            touch_event: touch_event.clone(),
            sample_dt,
            ball: ball.clone(),
            player: player.clone(),
            real_dodge_start: self.dodge_start_for_touch(player),
            classified_dodge: false,
            measure_start_time,
            pre_velocity,
            peak_impulse,
            peak_magnitude,
        });
    }

    /// Per-frame step: grow each pending flick's peak impulse from the live ball
    /// velocity, refresh its dodge evidence, and emit as soon as the peak clears
    /// the gates. Entries that never qualify are dropped once the window closes.
    fn update_and_resolve_pending_flicks(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        touch_classification_events: &[TouchClassificationEvent],
    ) {
        let current_velocity = ball.velocity();
        if let Some(velocity) = current_velocity {
            self.recent_ball_velocities
                .push_back((frame.time, velocity));
        }
        while self
            .recent_ball_velocities
            .front()
            .is_some_and(|(time, _)| frame.time - time > FLICK_BALL_HISTORY_SECONDS)
        {
            self.recent_ball_velocities.pop_front();
        }
        let mut pending = std::mem::take(&mut self.pending_flicks);
        let mut emitted = Vec::new();
        pending.retain_mut(|flick| {
            let elapsed = (frame.time - flick.touch_event.time).max(0.0);

            // Measure the impulse only over the (shorter) impulse window,
            // anchored on the latest touch; the entry is kept alive past it
            // purely so a late-replicating dodge byte can still confirm the
            // launch touch. Gravity compensation spans from the episode's
            // measurement anchor, which precedes the touch when this pending
            // inherited an earlier same-episode window.
            if elapsed <= FLICK_IMPULSE_WINDOW_SECONDS
                && let Some(velocity) = current_velocity
            {
                let measure_elapsed = (frame.time - flick.measure_start_time).max(0.0);
                let impulse = Self::gravity_compensated_impulse(
                    velocity,
                    flick.pre_velocity,
                    measure_elapsed,
                );
                let magnitude = impulse.length();
                if magnitude > flick.peak_magnitude {
                    flick.peak_magnitude = magnitude;
                    flick.peak_impulse = impulse;
                }
            }

            if flick.real_dodge_start.is_none() {
                flick.real_dodge_start = self.dodge_start_for_touch(&flick.player);
            }
            if !flick.classified_dodge {
                flick.classified_dodge = Self::classified_as_dodge_touch(
                    &flick.touch_event,
                    touch_classification_events,
                );
            }
            if self
                .challenged_carries
                .contains_key(&flick.player.player_id)
            {
                return true;
            }

            // A genuine dodge transition stands on its own; otherwise the touch
            // must have been classified as a dodge contact (the old pending
            // path) and have a recent control setup to synthesize a start from.
            let dodge_start = flick.real_dodge_start.clone().or_else(|| {
                if flick.classified_dodge {
                    self.pending_dodge_start_for_touch(&flick.player, &flick.touch_event)
                } else {
                    None
                }
            });
            let Some(dodge_start) = dodge_start else {
                return elapsed <= FLICK_PENDING_RETENTION_SECONDS;
            };
            let dodge_anchor_time = self.dodge_impulse_anchor_time(dodge_start.time);
            let is_musty_breezi_pose = dodge_start.has_musty_breezi_pose();
            let measured_from_dodge =
                dodge_anchor_time > flick.measure_start_time || is_musty_breezi_pose;
            let dodge_window_end = dodge_start.time
                + if is_musty_breezi_pose {
                    MUSTY_BREEZI_IMPULSE_WINDOW_SECONDS
                } else {
                    FLICK_DODGE_IMPULSE_WINDOW_SECONDS
                };
            if elapsed > FLICK_PENDING_RETENTION_SECONDS
                && !(measured_from_dodge && frame.time <= dodge_window_end)
            {
                return false;
            }

            // One flick per dodge. Extending the pending window so a late dodge
            // byte can confirm an earlier launch touch means several touches that
            // bracket a single dodge (a pre-dodge carry contact and the launch)
            // can each resolve against the same dodge start. Drop any candidate
            // for a dodge that already produced a flick — whether emitted on an
            // earlier frame or earlier in this same frame's batch — so the first
            // qualifying touch wins and the dodge is not double-counted.
            let same_dodge = |frame: usize, time: f32| {
                frame == dodge_start.frame
                    || (dodge_start.time - time).abs() < FLICK_SAME_DODGE_SECONDS
            };
            let already_emitted = self
                .last_emitted_dodge
                .get(&flick.player.player_id)
                .is_some_and(|&(frame, time)| same_dodge(frame, time))
                || emitted.iter().any(|event: &FlickEvent| {
                    event.player == flick.player.player_id
                        && same_dodge(event.dodge_frame, event.dodge_time)
                });
            if already_emitted {
                return false;
            }

            let resolved_impulse = if measured_from_dodge {
                let dodge_impulse =
                    self.ball_impulse_since(dodge_anchor_time, frame.time.min(dodge_window_end));
                if dodge_impulse.length() < FLICK_MIN_BALL_SPEED_CHANGE {
                    return true;
                }
                dodge_impulse
            } else {
                flick.peak_impulse
            };
            if let Some(event) = self.candidate_event(
                &flick.ball,
                &flick.player,
                &flick.touch_event,
                &dodge_start,
                resolved_impulse,
                flick.sample_dt,
            ) {
                emitted.push(event);
                return false;
            }
            true
        });
        self.pending_flicks = pending;
        for event in emitted {
            self.last_emitted_dodge
                .insert(event.player.clone(), (event.dodge_frame, event.dodge_time));
            self.apply_event(frame, event);
        }
    }

    /// The earlier of `dodge_time - FLICK_DODGE_IMPULSE_LEAD_SECONDS` and the
    /// second sample before the dodge's frame, so coarse sampling still leaves
    /// a pre-dodge reference.
    fn dodge_impulse_anchor_time(&self, dodge_time: f32) -> f32 {
        let lead_time = dodge_time - FLICK_DODGE_IMPULSE_LEAD_SECONDS;
        self.recent_ball_velocities
            .iter()
            .rev()
            .filter(|(time, _)| *time < dodge_time)
            .nth(1)
            .map_or(lead_time, |&(time, _)| time.min(lead_time))
    }

    /// Peak gravity-compensated ball velocity change from the last sample at or
    /// before `anchor_time` across the samples up to `end_time`.
    fn ball_impulse_since(&self, anchor_time: f32, end_time: f32) -> glam::Vec3 {
        let Some(&(reference_time, reference_velocity)) = self
            .recent_ball_velocities
            .iter()
            .rev()
            .find(|(time, _)| *time <= anchor_time)
        else {
            return glam::Vec3::ZERO;
        };
        self.recent_ball_velocities
            .iter()
            .filter(|(time, _)| *time > reference_time && *time <= end_time)
            .map(|&(time, velocity)| {
                Self::gravity_compensated_impulse(
                    velocity,
                    reference_velocity,
                    time - reference_time,
                )
            })
            .max_by(|left, right| left.length().total_cmp(&right.length()))
            .unwrap_or(glam::Vec3::ZERO)
    }

    fn apply_touch_events(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_events: &[TouchEvent],
    ) {
        let pre_velocity = self
            .previous_ball_velocity
            .or_else(|| ball.velocity())
            .unwrap_or(glam::Vec3::ZERO);

        for touch_event in touch_events {
            let Some(player_id) = touch_event.player.as_ref() else {
                continue;
            };
            let Some(player) = players
                .players
                .iter()
                .find(|player| &player.player_id == player_id)
            else {
                continue;
            };
            // Open a measurement window for any touch by a dribbling player; the
            // impulse, dodge, and confidence gates resolve over the window in
            // `update_and_resolve_pending_flicks`.
            self.store_pending_flick(ball, player, touch_event, pre_velocity, frame.dt);
        }
    }

    fn reset_live_play_state(&mut self, ball: &BallFrameState) {
        self.active_setups.clear();
        self.recent_setups.clear();
        self.airborne_setups.clear();
        self.recent_airborne_setups.clear();
        self.recent_dodge_starts.clear();
        self.pending_flicks.clear();
        self.recent_touch_times.clear();
        self.challenged_carries.clear();
        self.interrupted_carries.clear();
        self.recent_ball_velocities.clear();
        self.previous_dodge_active.clear();
        self.previous_non_dodge_pose.clear();
        self.recent_orientations.clear();
        self.last_emitted_dodge.clear();
        self.previous_ball_velocity = ball.velocity();
    }

    fn update_with_touch_classification_events(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_state: &TouchState,
        touch_classification_events: &[TouchClassificationEvent],
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.events.begin_update();
        if !live_play_state.is_live_play {
            self.reset_live_play_state(ball);
            return Ok(());
        }
        self.prune_recent_state(frame.time);
        self.update_carry_challenges(frame, ball, players, &touch_state.touch_events);
        self.update_control_setups(
            frame,
            ball,
            players,
            &touch_state.touch_events,
            touch_state.last_touch_player.as_ref(),
        );
        self.update_airborne_setups(
            frame,
            ball,
            players,
            &touch_state.touch_events,
            touch_state.last_touch_player.as_ref(),
        );
        self.track_dodge_starts(frame, players);
        self.apply_touch_events(frame, ball, players, &touch_state.touch_events);
        self.update_and_resolve_pending_flicks(frame, ball, touch_classification_events);
        self.previous_ball_velocity = ball.velocity();
        Ok(())
    }

    pub fn update(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        touch_state: &TouchState,
        touch: &TouchCalculator,
        live_play_state: &LivePlayState,
    ) -> SubtrActorResult<()> {
        self.update_with_touch_classification_events(
            frame,
            ball,
            players,
            touch_state,
            touch.events(),
            live_play_state,
        )
    }
}

#[cfg(test)]
#[path = "flick_tests.rs"]
mod tests;
