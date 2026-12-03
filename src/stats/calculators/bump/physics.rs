use super::contact::{
    contact_point_velocity, front_bumper_alignment, is_grounded, rigid_body_velocity,
    world_angular_velocity_rad,
};
use super::{
    BUMP_GROUNDED_FLAT_MIN_VICTIM_IMPULSE, BUMP_IMPULSE_MEASURE_WINDOW_SECONDS,
    BUMP_MAX_CONTACT_GAP, BUMP_MAX_SAMPLE_DT, BUMP_MIN_VICTIM_IMPULSE,
    BUMP_MUTUAL_MIN_APPROACH_CLOSING, BUMP_MUTUAL_MIN_LARGER_IMPULSE, BUMP_MUTUAL_MIN_REL_SPEED,
    BUMP_MUTUAL_MIN_SEPARATION_IMPULSE, BUMP_MUTUAL_MIN_SMALLER_IMPULSE,
    BUMP_MUTUAL_OPPOSING_MIN_SEPARATION_IMPULSE, BUMP_ONE_SIDED_MAX_CONTACT_GAP,
    BUMP_ONE_SIDED_MIN_CLOSING_SPEED, BUMP_ONE_SIDED_MIN_INITIATOR_APPROACH,
    BUMP_ONE_SIDED_MIN_VICTIM_IMPULSE_MAG, BUMP_ONE_SIDED_MIN_VICTIM_PUSH,
    BUMP_ONE_SIDED_POP_MIN_VICTIM_PUSH, BUMP_ONE_SIDED_POP_MIN_Z, BumpEvent,
    CAR_FLOOR_LANDING_MAX_Z, CAR_GRAVITY_Z, EvaluatedBumpCandidate, PendingBumpContact,
};
use crate::stats::calculators::wall_aerial::arena_wall_aerial_surface_contact;
use crate::{
    ArenaGeometry, CarHitbox, STANDARD_GOAL_LINE_Y, STANDARD_GOAL_MOUTH_HALF_WIDTH_X,
    STANDARD_GOAL_MOUTH_HEIGHT_Z, car_hitbox_min_world_z, quat_to_glam, vec_to_glam,
};

/// Goal interior bounds, relative to the goal mouth.
const GOAL_MOUTH_X_MARGIN: f32 = 893.0 - STANDARD_GOAL_MOUTH_HALF_WIDTH_X;
const GOAL_MOUTH_Z_MARGIN: f32 = 642.0 - STANDARD_GOAL_MOUTH_HEIGHT_Z;
const GOAL_DEPTH_Y: f32 = 6000.0 - STANDARD_GOAL_LINE_Y;
/// How far in front of the end wall a goal line can sit and still be a mouth
/// set into that wall.
const GOAL_MOUTH_IN_END_WALL_TOLERANCE: f32 = 100.0;
const WALL_SURFACE_PROXIMITY_MAX: f32 = 82.0;
const WALL_RAMP_PROXIMITY_MAX: f32 = 135.0;
const CEILING_SURFACE_PROXIMITY_MAX: f32 = 80.0;

#[derive(Debug, Clone, Copy)]
struct MeasuredCarImpulse {
    /// Net gravity-, surface-bounce-, and smooth-turn-compensated 3D velocity change.
    dv_net: glam::Vec3,
    /// Unexplained impulse magnitude after subtracting smooth ground turning.
    unexplained_mag: f32,
    /// Projection of `dv_net` away from the other car (`dv_net · away_normal`).
    push_away: f32,
    /// Rocket League `BumpCar`-style lift along victim's surface up-axis (or +Z airborne).
    lift_pop: f32,
    /// Angular-velocity change magnitude in `rad/s` across the same interval.
    ang_impulse_rad: f32,
    /// True if `dv_net` looks like an isolated self-jump from the ground.
    looks_like_self_jump: bool,
    /// True if the car stayed flat on the ground throughout the contact window.
    stayed_flat_grounded: bool,
    /// True if the sample coincided with a hard landing onto the floor.
    had_hard_floor_landing: bool,
}

/// Evaluates a pending contact across synchronized post-contact samples (both
/// cars measured over the exact same `[pre_time, post_time]` interval) so
/// unrelated kicks at different times can never be merged into a fake mutual
/// collision.
pub(super) fn evaluate_pending_bump(
    arena: &ArenaGeometry,
    resolved_frame: usize,
    resolved_time: f32,
    pending: &PendingBumpContact,
    centirad_scale: bool,
) -> Option<EvaluatedBumpCandidate> {
    if pending.min_contact_gap > BUMP_MAX_CONTACT_GAP || pending.post_samples.is_empty() {
        return None;
    }

    let n = pending.contact_normal_a_to_b;
    if !n.is_finite() || n.length_squared() < 0.5 {
        return None;
    }

    let v_a_pre = rigid_body_velocity(&pending.pre_body_a);
    let v_b_pre = rigid_body_velocity(&pending.pre_body_b);
    let v_a_contact =
        contact_point_velocity(&pending.pre_body_a, pending.contact_point_a, centirad_scale);
    let v_b_contact =
        contact_point_velocity(&pending.pre_body_b, pending.contact_point_b, centirad_scale);

    let pre_center_delta =
        vec_to_glam(&pending.pre_body_b.location) - vec_to_glam(&pending.pre_body_a.location);
    let n_center = if pre_center_delta.length_squared() > 1.0 {
        pre_center_delta.normalize()
    } else {
        n
    };
    let rel_vel_pre = v_a_pre - v_b_pre;
    let rel_speed_3d = rel_vel_pre.length();
    // When two cars clip corners or side-slam in tight contact (`gap <= 10 uu`),
    // RocketSim's BumpCar impulse and restitution act along the converging
    // relative-approach axis as well as the OBB surface normal. Require tight
    // contact so a loose-gap overhead pass/ball-hit cannot hijack `n_approach`.
    let n_approach = (pending.min_contact_gap <= 10.0 && rel_speed_3d >= BUMP_MUTUAL_MIN_REL_SPEED)
        .then(|| rel_vel_pre / rel_speed_3d)
        .filter(|axis| axis.dot(n_center) > 0.15);

    let closing_speed_3d = rel_vel_pre.dot(n).max(rel_vel_pre.dot(n_center));
    let contact_closing_speed = (v_a_contact - v_b_contact).dot(n).max(closing_speed_3d);
    let approach_a = v_a_pre
        .dot(n)
        .max(v_a_pre.dot(n_center))
        .max(v_a_contact.dot(n));
    let approach_b = v_b_pre
        .dot(-n)
        .max(v_b_pre.dot(-n_center))
        .max(v_b_contact.dot(-n));

    let bumper_a = front_bumper_alignment(
        &pending.contact_body_a,
        pending.hitbox_a,
        pending.contact_point_a,
        n_center,
    );
    let bumper_b = front_bumper_alignment(
        &pending.contact_body_b,
        pending.hitbox_b,
        pending.contact_point_b,
        -n_center,
    );

    let measure_window = BUMP_IMPULSE_MEASURE_WINDOW_SECONDS
        .max(pending.open_dt * 1.15)
        .min(BUMP_MAX_SAMPLE_DT);

    let mut best_candidate: Option<EvaluatedBumpCandidate> = None;

    for (sample_idx, post) in pending.post_samples.iter().enumerate() {
        if post.time <= pending.pre_time {
            continue;
        }
        let after_contact = post.time - pending.contact_time;
        if after_contact > measure_window
            && !(sample_idx == 0 && post.time - pending.pre_time <= BUMP_MAX_SAMPLE_DT)
        {
            continue;
        }

        let imp_a = measure_car_impulse_at(
            arena,
            &pending.pre_body_a,
            pending.pre_time,
            pending.hitbox_a,
            pending.pre_smooth_accel_a,
            -n,
            n_approach.map(|a| -a),
            post.time,
            &post.body_a,
            centirad_scale,
        );
        let imp_b = measure_car_impulse_at(
            arena,
            &pending.pre_body_b,
            pending.pre_time,
            pending.hitbox_b,
            pending.pre_smooth_accel_b,
            n,
            n_approach,
            post.time,
            &post.body_b,
            centirad_scale,
        );

        if let Some(candidate) = score_synchronized_pair(
            resolved_frame,
            resolved_time,
            pending,
            n,
            n_approach,
            closing_speed_3d,
            contact_closing_speed,
            rel_speed_3d,
            approach_a,
            approach_b,
            bumper_a,
            bumper_b,
            imp_a,
            imp_b,
        ) {
            let replace = best_candidate
                .as_ref()
                .is_none_or(|current| candidate.quality_score > current.quality_score);
            if replace {
                best_candidate = Some(candidate);
            }
        }
    }

    best_candidate
}

#[allow(clippy::too_many_arguments)]
fn score_synchronized_pair(
    resolved_frame: usize,
    resolved_time: f32,
    pending: &PendingBumpContact,
    n: glam::Vec3,
    n_approach: Option<glam::Vec3>,
    closing_speed_3d: f32,
    contact_closing_speed: f32,
    rel_speed_3d: f32,
    approach_a: f32,
    approach_b: f32,
    bumper_a: f32,
    bumper_b: f32,
    imp_a: MeasuredCarImpulse,
    imp_b: MeasuredCarImpulse,
) -> Option<EvaluatedBumpCandidate> {
    // Discount self-dodge impulse when checking if a car provides independent
    // evidence of having been hit. A fresh dodge injects ~500 uu/s on its own.
    let eff_mag_a = if pending.dodge_started_a {
        (imp_a.unexplained_mag - 550.0).max(0.0)
    } else {
        imp_a.unexplained_mag
    };
    let eff_mag_b = if pending.dodge_started_b {
        (imp_b.unexplained_mag - 550.0).max(0.0)
    } else {
        imp_b.unexplained_mag
    };

    // Momentum decomposition over the single synchronized interval:
    // - `dv_rel = dv_b - dv_a` captures mutual contact separation.
    // - `2 * dv_com = dv_a + dv_b` captures Rocket League's asymmetric extra
    //   `BumpCar` launch impulse (non-zero when one car receives extra launch).
    let dv_rel = imp_b.dv_net - imp_a.dv_net;
    let two_dv_com = imp_a.dv_net + imp_b.dv_net;
    let sep_impulse = n_approach.map_or(dv_rel.dot(n), |axis| dv_rel.dot(n).max(dv_rel.dot(axis)));
    let com_forward_a_to_b = n_approach.map_or(two_dv_com.dot(n), |axis| {
        if dv_rel.dot(axis) > dv_rel.dot(n) {
            two_dv_com.dot(axis)
        } else {
            two_dv_com.dot(n)
        }
    });
    let opposing_dot = imp_a.dv_net.dot(imp_b.dv_net);

    // Stage 1: Did a genuine car-car collision occur over this interval?
    let both_pushed_apart = imp_a.push_away >= 85.0 && imp_b.push_away >= 85.0;
    let opposing_3d = opposing_dot < -18_000.0;
    let smaller_raw = imp_a.unexplained_mag.min(imp_b.unexplained_mag);
    let larger_raw = imp_a.unexplained_mag.max(imp_b.unexplained_mag);
    let smaller_eff = eff_mag_a.min(eff_mag_b);
    let larger_eff = eff_mag_a.max(eff_mag_b);

    let mutual_collision = contact_closing_speed >= BUMP_MUTUAL_MIN_APPROACH_CLOSING
        && rel_speed_3d >= BUMP_MUTUAL_MIN_REL_SPEED
        && smaller_raw >= BUMP_MUTUAL_MIN_SMALLER_IMPULSE
        && larger_raw >= BUMP_MUTUAL_MIN_LARGER_IMPULSE
        && (larger_eff >= 260.0 || (both_pushed_apart && larger_raw >= 550.0))
        && ((sep_impulse >= BUMP_MUTUAL_MIN_SEPARATION_IMPULSE
            && (both_pushed_apart || smaller_eff >= 120.0))
            || (sep_impulse >= BUMP_MUTUAL_OPPOSING_MIN_SEPARATION_IMPULSE
                && (both_pushed_apart || opposing_3d)));

    // Directed one-sided launch hypotheses require positive directional approach
    // from the proposed initiator (so a stationary car cannot receive credit for
    // hitting a car that drove into it and decelerated).
    let one_sided_a_to_b = is_clear_one_sided_launch(
        pending.min_contact_gap,
        contact_closing_speed,
        approach_a,
        bumper_a,
        pending.dodge_started_a,
        pending.dodge_started_b,
        pending.ball_confounder_b,
        &imp_b,
    );
    let one_sided_b_to_a = is_clear_one_sided_launch(
        pending.min_contact_gap,
        contact_closing_speed,
        approach_b,
        bumper_b,
        pending.dodge_started_b,
        pending.dodge_started_a,
        pending.ball_confounder_a,
        &imp_a,
    );

    if !mutual_collision && !one_sided_a_to_b && !one_sided_b_to_a {
        return None;
    }

    // Stage 2: Strictly anti-symmetric directional attribution (`A -> B` positive,
    // `B -> A` negative).
    let impulse_asymmetry = eff_mag_b - eff_mag_a;
    let lift_asymmetry = imp_b.lift_pop - imp_a.lift_pop;
    let approach_asymmetry = approach_a - approach_b;
    let bumper_asymmetry = bumper_a - bumper_b;
    let dodge_asymmetry = match (pending.dodge_started_a, pending.dodge_started_b) {
        (true, false) => 1.0,
        (false, true) => -1.0,
        _ => 0.0,
    };
    let ang_asymmetry = (imp_b.ang_impulse_rad - imp_a.ang_impulse_rad).clamp(-4.0, 4.0);

    let attribution_margin_a_to_b = 0.75 * impulse_asymmetry
        + 0.35 * com_forward_a_to_b
        + 0.75 * lift_asymmetry
        + 0.45 * approach_asymmetry
        + 450.0 * bumper_asymmetry
        + 350.0 * dodge_asymmetry
        + 35.0 * ang_asymmetry;

    // `pending.player_a` is canonically <= `pending.player_b` by `player_sort_key`,
    // so an exact zero-margin tie resolves deterministically independent of input
    // player slice order.
    let a_is_initiator = if !mutual_collision {
        if one_sided_a_to_b && !one_sided_b_to_a {
            if attribution_margin_a_to_b < -250.0 {
                return None;
            }
            true
        } else if one_sided_b_to_a && !one_sided_a_to_b {
            if attribution_margin_a_to_b > 250.0 {
                return None;
            }
            false
        } else if attribution_margin_a_to_b.abs() >= 1e-3 {
            attribution_margin_a_to_b > 0.0
        } else {
            true
        }
    } else if attribution_margin_a_to_b.abs() >= 1e-3 {
        attribution_margin_a_to_b > 0.0
    } else {
        true
    };

    // The initiator is the car that was driving into the other one; in a
    // head-on where both were, the faster-approaching one. The impulse terms
    // above cannot tell a rear-ending car's deceleration from being hit.
    let a_is_initiator = match pending.pre_contact_approaches {
        Some((approach_a, approach_b)) if (approach_a - approach_b).abs() >= 1e-3 => {
            approach_a > approach_b
        }
        _ => a_is_initiator,
    };

    let (
        initiator,
        victim,
        initiator_is_team_0,
        victim_is_team_0,
        initiator_pos,
        victim_pos,
        victim_imp,
        init_imp,
        init_approach,
        init_dodge_started,
        init_ball_confounder,
        victim_ball_confounder,
        signed_margin,
    ) = if a_is_initiator {
        (
            &pending.player_a,
            &pending.player_b,
            pending.is_team_0_a,
            pending.is_team_0_b,
            pending.contact_pos_a,
            pending.contact_pos_b,
            imp_b,
            imp_a,
            approach_a,
            pending.dodge_started_a,
            pending.ball_confounder_a,
            pending.ball_confounder_b,
            attribution_margin_a_to_b,
        )
    } else {
        (
            &pending.player_b,
            &pending.player_a,
            pending.is_team_0_b,
            pending.is_team_0_a,
            pending.contact_pos_b,
            pending.contact_pos_a,
            imp_a,
            imp_b,
            approach_b,
            pending.dodge_started_b,
            pending.ball_confounder_b,
            pending.ball_confounder_a,
            -attribution_margin_a_to_b,
        )
    };

    // Guard against attributing initiation to a car rapidly retreating from contact.
    if !init_dodge_started && init_approach < -350.0 {
        return None;
    }

    let reported_victim_impulse = victim_imp.push_away.max(victim_imp.unexplained_mag);
    let min_victim_impulse = if victim_imp.stayed_flat_grounded && init_imp.stayed_flat_grounded {
        BUMP_GROUNDED_FLAT_MIN_VICTIM_IMPULSE
    } else {
        BUMP_MIN_VICTIM_IMPULSE
    };
    if reported_victim_impulse < min_victim_impulse {
        return None;
    }

    if pending.min_contact_gap > 10.0 && victim_imp.push_away < 140.0 {
        return None;
    }
    if victim_ball_confounder && pending.min_contact_gap > 8.0 && victim_imp.push_away < 260.0 {
        return None;
    }

    let strength =
        (sep_impulse.max(0.0) + 0.85 * reported_victim_impulse + 0.35 * closing_speed_3d.max(0.0))
            .max(reported_victim_impulse);

    // Separate collision certainty from directional attribution certainty so an
    // ambiguous-role symmetric crash cannot report near-1.0 confidence.
    let gap_factor = (1.0 - (pending.min_contact_gap / BUMP_MAX_CONTACT_GAP)).clamp(0.0, 1.0);
    let impulse_factor =
        ((reported_victim_impulse.max(sep_impulse) - 240.0) / 900.0).clamp(0.0, 1.0);
    let mutual_bonus = if mutual_collision && init_imp.unexplained_mag >= 140.0 {
        0.20
    } else if victim_imp.ang_impulse_rad >= 1.5 {
        0.06
    } else {
        0.0
    };
    let collision_confidence =
        (0.28 + 0.28 * gap_factor + 0.26 * impulse_factor + mutual_bonus).clamp(0.0, 1.0);
    let attribution_confidence = (signed_margin.max(0.0) / 650.0).clamp(0.0, 1.0);
    let confidence =
        (collision_confidence * (0.55 + 0.45 * attribution_confidence)).clamp(0.0, 1.0);

    let quality_score = (if mutual_collision { 1000.0 } else { 0.0 })
        + 2.0 * init_imp.unexplained_mag.min(victim_imp.unexplained_mag)
        + sep_impulse.max(0.0)
        + 15.0 * victim_imp.ang_impulse_rad.min(4.0)
        - 30.0 * pending.min_contact_gap;

    Some(EvaluatedBumpCandidate {
        event: BumpEvent {
            time: pending.contact_time,
            frame: pending.contact_frame,
            resolved_time,
            resolved_frame,
            initiator: initiator.clone(),
            victim: victim.clone(),
            initiator_is_team_0,
            victim_is_team_0,
            is_team_bump: initiator_is_team_0 == victim_is_team_0,
            strength,
            confidence,
            contact_distance: pending.min_contact_gap,
            closing_speed: closing_speed_3d.max(0.0),
            victim_impulse: reported_victim_impulse,
            initiator_position: vec3_to_array(initiator_pos),
            victim_position: vec3_to_array(victim_pos),
        },
        initiator_push_away: init_imp.push_away,
        initiator_ball_confounder: init_ball_confounder,
        quality_score,
    })
}

#[allow(clippy::too_many_arguments)]
fn is_clear_one_sided_launch(
    min_contact_gap: f32,
    closing_speed_3d: f32,
    initiator_approach: f32,
    initiator_bumper: f32,
    initiator_dodge_started: bool,
    victim_dodge_started: bool,
    victim_ball_confounder: bool,
    victim_imp: &MeasuredCarImpulse,
) -> bool {
    if min_contact_gap > BUMP_ONE_SIDED_MAX_CONTACT_GAP
        || victim_dodge_started
        || victim_ball_confounder
        || victim_imp.looks_like_self_jump
        || victim_imp.had_hard_floor_landing
    {
        return false;
    }

    let initiator_approaching = initiator_approach >= BUMP_ONE_SIDED_MIN_INITIATOR_APPROACH
        || (initiator_dodge_started && initiator_approach >= 50.0);
    let pair_closing_ok = closing_speed_3d >= BUMP_ONE_SIDED_MIN_CLOSING_SPEED
        || (initiator_dodge_started && closing_speed_3d >= -250.0);
    if !initiator_approaching || !pair_closing_ok {
        return false;
    }

    // Reject a proposed initiator that was facing away rear-first without
    // dodging or high reverse closing speed.
    if initiator_bumper < -0.55 && !initiator_dodge_started && initiator_approach < 450.0 {
        return false;
    }

    let strong_push = victim_imp.push_away >= BUMP_ONE_SIDED_MIN_VICTIM_PUSH
        && victim_imp.unexplained_mag >= BUMP_ONE_SIDED_MIN_VICTIM_IMPULSE_MAG;
    let pop_launch = victim_imp.lift_pop >= BUMP_ONE_SIDED_POP_MIN_Z
        && victim_imp.push_away >= BUMP_ONE_SIDED_POP_MIN_VICTIM_PUSH
        && victim_imp.unexplained_mag >= BUMP_ONE_SIDED_MIN_VICTIM_IMPULSE_MAG;

    strong_push || pop_launch
}

#[allow(clippy::too_many_arguments)]
fn measure_car_impulse_at(
    arena: &ArenaGeometry,
    pre_body: &boxcars::RigidBody,
    pre_time: f32,
    hitbox: CarHitbox,
    pre_smooth_accel: glam::Vec3,
    away_normal: glam::Vec3,
    away_approach: Option<glam::Vec3>,
    post_time: f32,
    post_body: &boxcars::RigidBody,
    centirad_scale: bool,
) -> MeasuredCarImpulse {
    let dt = (post_time - pre_time).max(1e-4);
    let pre_pos = vec_to_glam(&pre_body.location);
    let pre_vel = rigid_body_velocity(pre_body);
    let post_pos = vec_to_glam(&post_body.location);
    let post_vel = rigid_body_velocity(post_body);

    let pre_grounded = is_grounded(pre_pos, pre_vel);
    let post_grounded = is_grounded(post_pos, post_vel);

    // Compensate gravity only while airborne.
    let mut dv = post_vel - pre_vel;
    if !(pre_grounded && post_grounded) {
        let airborne_fraction = if !pre_grounded && !post_grounded {
            1.0
        } else {
            0.5
        };
        dv.z -= CAR_GRAVITY_Z * dt * airborne_fraction;
    }

    let post_min_z = car_hitbox_min_world_z(post_body, hitbox).unwrap_or(post_pos.z);
    let near_floor = post_pos.z <= CAR_FLOOR_LANDING_MAX_Z || post_min_z <= 10.0;
    let had_hard_floor_landing =
        pre_vel.z < -250.0 && near_floor && post_vel.z < 120.0 && dv.z > 150.0;

    // Remove velocity changes explained by actual floor, wall, ramp, or ceiling contact.
    dv = subtract_arena_surface_bounce(
        arena, pre_body, post_body, hitbox, pre_pos, pre_vel, post_pos, dt, dv,
    );

    // Discount smooth ground steering/turning when the car stays grounded.
    let stayed_flat_grounded = pre_grounded && post_grounded && dv.z.abs() < 90.0;
    let mut unexplained_dv = dv;
    if stayed_flat_grounded {
        let expected_turn = pre_smooth_accel * dt;
        let expected_len = expected_turn.length();
        if expected_len > 1.0 {
            let dir = expected_turn / expected_len;
            let aligned = unexplained_dv.dot(dir).clamp(0.0, expected_len);
            unexplained_dv -= dir * aligned;
        }
    }

    let unexplained_mag = unexplained_dv.length();
    let push_away = away_approach
        .map_or(unexplained_dv.dot(away_normal), |axis| {
            unexplained_dv
                .dot(away_normal)
                .max(unexplained_dv.dot(axis))
        })
        .max(0.0);

    // RocketSim `BumpCar` applies lift along the victim's surface up-axis when
    // grounded/on-wall, or world +Z when airborne.
    let pre_on_wall = arena_wall_aerial_surface_contact(arena, pre_body).is_some();
    let lift_axis = if pre_grounded || pre_on_wall {
        let up = quat_to_glam(&pre_body.rotation) * glam::Vec3::Z;
        if up.length_squared() > 0.5 {
            up.normalize()
        } else {
            glam::Vec3::Z
        }
    } else {
        glam::Vec3::Z
    };
    let lift_pop = if post_vel.dot(lift_axis) > 80.0 {
        dv.dot(lift_axis).clamp(0.0, 450.0)
    } else {
        0.0
    };

    let pre_omega = world_angular_velocity_rad(pre_body, centirad_scale);
    let post_omega = world_angular_velocity_rad(post_body, centirad_scale);
    let ang_impulse_rad = (post_omega - pre_omega).length();

    let horiz_mag = glam::Vec2::new(unexplained_dv.x, unexplained_dv.y).length();
    let looks_like_self_jump = pre_grounded && horiz_mag < 150.0 && dv.z >= 140.0 && dv.z <= 540.0;

    MeasuredCarImpulse {
        dv_net: unexplained_dv,
        unexplained_mag,
        push_away,
        lift_pop,
        ang_impulse_rad,
        looks_like_self_jump,
        stayed_flat_grounded,
        had_hard_floor_landing,
    }
}

/// Compensates velocity changes explained by genuine contact with arena
/// surfaces (floor landing, the arena's walls and corners via
/// [`ArenaGeometry::nearest_wall`], goal interiors, curved wall-base ramps,
/// and ceiling). Tightly gated on surface proximity so mid-field collisions
/// ~150 uu from a wall are never falsely subtracted.
#[allow(clippy::too_many_arguments)]
pub(super) fn subtract_arena_surface_bounce(
    arena: &ArenaGeometry,
    pre_body: &boxcars::RigidBody,
    post_body: &boxcars::RigidBody,
    hitbox: CarHitbox,
    pre_pos: glam::Vec3,
    pre_vel: glam::Vec3,
    post_pos: glam::Vec3,
    dt: f32,
    mut dv: glam::Vec3,
) -> glam::Vec3 {
    // 1. Floor landing reaction.
    let post_min_z = car_hitbox_min_world_z(post_body, hitbox).unwrap_or(post_pos.z);
    if pre_vel.z < -120.0
        && (post_pos.z <= CAR_FLOOR_LANDING_MAX_Z || post_min_z <= 10.0)
        && dv.z > 100.0
    {
        let max_floor_z = (-pre_vel.z) + 45.0;
        let removed_z = dv.z.min(max_floor_z).max(0.0);
        dv.z -= removed_z;
    }

    // 2. Walls, curved corners, and goal interior surfaces.
    let (_, outward_pre, dist_pre) = arena.nearest_wall(pre_pos);
    let (_, outward_post, dist_post) = arena.nearest_wall(post_pos);
    let min_wall_dist = dist_pre.min(dist_post);

    let goal_mouth = arena.goal_mouth();
    let goal_half_width_x = goal_mouth.map(|mouth| mouth.half_width_x + GOAL_MOUTH_X_MARGIN);
    let goal_back_y = goal_mouth.map(|mouth| mouth.line_y + GOAL_DEPTH_Y);
    let in_goal_mouth = goal_mouth.is_some_and(|mouth| {
        post_pos.x.abs() < mouth.half_width_x + GOAL_MOUTH_X_MARGIN
            && post_pos.z < mouth.height_z + GOAL_MOUTH_Z_MARGIN
    });
    let in_goal_interior = goal_mouth.is_some_and(|mouth| {
        in_goal_mouth
            && post_pos.y.abs() > mouth.line_y - 60.0
            && post_pos.y.abs() <= mouth.line_y + GOAL_DEPTH_Y + 40.0
    });

    // If the car is significantly outside the arena's walls and not inside a
    // goal (e.g. a custom map), skip the wall math.
    if min_wall_dist < -35.0 && !in_goal_interior {
        return dv;
    }

    let mut wall_normals: [(glam::Vec3, f32, f32); 3] = [(glam::Vec3::ZERO, 0.0, 0.0); 3];
    let mut wall_count = 0usize;
    let mut push_surface = |inward_normal: glam::Vec3, pre_d: f32, post_d: f32| {
        if wall_count < wall_normals.len() {
            wall_normals[wall_count] = (inward_normal, pre_d, post_d);
            wall_count += 1;
        }
    };

    if let (true, Some(goal_half_width_x), Some(goal_back_y)) =
        (in_goal_interior, goal_half_width_x, goal_back_y)
    {
        // Inside the goal: check the goal's own back and side walls, never the
        // field's back-wall plane.
        let back_pre = goal_back_y - pre_pos.y.abs();
        let back_post = goal_back_y - post_pos.y.abs();
        if back_pre.min(back_post) <= WALL_SURFACE_PROXIMITY_MAX && back_pre.min(back_post) >= -25.0
        {
            let sign_y = if post_pos.y >= 0.0 { -1.0 } else { 1.0 };
            push_surface(glam::Vec3::new(0.0, sign_y, 0.0), back_pre, back_post);
        }
        let side_pre = goal_half_width_x - pre_pos.x.abs();
        let side_post = goal_half_width_x - post_pos.x.abs();
        if side_pre.min(side_post) <= WALL_SURFACE_PROXIMITY_MAX && side_pre.min(side_post) >= -25.0
        {
            let sign_x = if post_pos.x >= 0.0 { -1.0 } else { 1.0 };
            push_surface(glam::Vec3::new(sign_x, 0.0, 0.0), side_pre, side_post);
        }
    } else {
        let outward = if dist_post <= dist_pre {
            outward_post
        } else {
            outward_pre
        };
        let is_back_surface = outward.y.abs() > outward.x.abs();
        // A goal standing in front of the end wall (Throwback) leaves it solid.
        let mouth_in_back_wall = goal_mouth.is_some_and(|mouth| {
            mouth.line_y >= arena.back_wall_y - GOAL_MOUTH_IN_END_WALL_TOLERANCE
        });
        let excluded_by_goal_mouth = is_back_surface && in_goal_mouth && mouth_in_back_wall;
        if !excluded_by_goal_mouth && min_wall_dist <= WALL_RAMP_PROXIMITY_MAX {
            push_surface(-outward, dist_pre, dist_post);
        }
    }

    // 3. Ceiling.
    let ceil_pre = arena.ceiling_z - pre_pos.z;
    let ceil_post = arena.ceiling_z - post_pos.z;
    if ceil_pre.min(ceil_post) <= CEILING_SURFACE_PROXIMITY_MAX && ceil_pre.min(ceil_post) >= -25.0
    {
        push_surface(glam::Vec3::new(0.0, 0.0, -1.0), ceil_pre, ceil_post);
    }

    let post_up = quat_to_glam(&post_body.rotation) * glam::Vec3::Z;
    let pre_on_wall = arena_wall_aerial_surface_contact(arena, pre_body).is_some();

    for &(inward_normal, pre_d, post_d) in &wall_normals[..wall_count] {
        let into_surface_speed = -pre_vel.dot(inward_normal);
        if into_surface_speed <= 160.0 {
            continue;
        }

        let min_d = pre_d.min(post_d);
        let could_reach_surface = post_d <= WALL_SURFACE_PROXIMITY_MAX
            || pre_d - into_surface_speed * dt <= WALL_SURFACE_PROXIMITY_MAX;

        // Flat wall/corner/ceiling rebound requires genuine surface contact.
        if min_d <= WALL_SURFACE_PROXIMITY_MAX && could_reach_surface {
            let along_normal = dv.dot(inward_normal);
            if along_normal > 120.0 {
                let max_rebound = into_surface_speed * 1.45;
                let removed = along_normal.min(max_rebound);
                dv -= inward_normal * removed;
            }
        }

        // Curved floor-to-wall ramp redirection (radius ~256 uu at wall base):
        // require the car to be near the base curve AND actually pitching/climbing
        // onto the wall rather than popping off mid-field.
        if inward_normal.z == 0.0
            && post_pos.z < 260.0
            && dv.z > 120.0
            && min_d <= WALL_RAMP_PROXIMITY_MAX
            && (pre_on_wall
                || post_up.dot(inward_normal) > 0.15
                || (post_d <= 95.0 && post_pos.z > pre_pos.z + 10.0))
        {
            let ramp_z_explained = dv.z.min(into_surface_speed * 1.05);
            dv.z -= ramp_z_explained;
        }
    }

    dv
}

fn vec3_to_array(v: glam::Vec3) -> [f32; 3] {
    [v.x, v.y, v.z]
}
