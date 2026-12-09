use std::collections::VecDeque;

use super::{
    BUMP_APPROACH_LOOKBACK_SECONDS, BUMP_APPROACH_SEPARATION_GAP, BUMP_CONTACT_GAP_SAMPLES,
    CAR_GROUNDED_MAX_Z, CAR_MAX_SMOOTH_GROUND_ACCEL, PlayerHistorySample,
};
use crate::{
    CarHitbox, car_hitbox_pair_contact, car_hitbox_pair_contact_gap, glam_to_quat, glam_to_vec,
    quat_to_glam, vec_to_glam,
};

/// Result of swept oriented-hitbox contact detection over `[prev_time, curr_time]`.
#[derive(Debug, Clone, Copy)]
pub(super) struct SweptContactResult {
    pub(super) min_gap: f32,
    pub(super) contact_time: f32,
    pub(super) normal_a_to_b: glam::Vec3,
    pub(super) pos_a: glam::Vec3,
    pub(super) pos_b: glam::Vec3,
    pub(super) contact_point_a: glam::Vec3,
    pub(super) contact_point_b: glam::Vec3,
    pub(super) contact_body_a: boxcars::RigidBody,
    pub(super) contact_body_b: boxcars::RigidBody,
}

pub(super) fn is_grounded(pos: glam::Vec3, vel: glam::Vec3) -> bool {
    pos.z <= CAR_GROUNDED_MAX_Z && vel.z.abs() < 65.0
}

pub(super) fn rigid_body_velocity(rigid_body: &boxcars::RigidBody) -> glam::Vec3 {
    rigid_body
        .linear_velocity
        .as_ref()
        .map(vec_to_glam)
        .unwrap_or(glam::Vec3::ZERO)
}

/// Returns world-space angular velocity in `rad/s`, normalizing replay
/// `0.01 rad/s` (centi-rad/s) values when detected.
pub(super) fn world_angular_velocity_rad(
    rigid_body: &boxcars::RigidBody,
    centirad_scale: bool,
) -> glam::Vec3 {
    let Some(raw) = rigid_body.angular_velocity.as_ref() else {
        return glam::Vec3::ZERO;
    };
    let w = vec_to_glam(raw);
    let mag = w.length();
    if !mag.is_finite() || mag <= 1e-4 {
        return glam::Vec3::ZERO;
    }
    let scaled = if centirad_scale || mag > 10.0 {
        w * 0.01
    } else {
        w
    };
    let scaled_mag = scaled.length();
    if scaled_mag > 6.5 {
        scaled * (6.5 / scaled_mag)
    } else {
        scaled
    }
}

/// Velocity of a specific world-space contact point on a car (`v + ω × r`).
pub(super) fn contact_point_velocity(
    body: &boxcars::RigidBody,
    contact_point: glam::Vec3,
    centirad_scale: bool,
) -> glam::Vec3 {
    let linear = rigid_body_velocity(body);
    let omega = world_angular_velocity_rad(body, centirad_scale);
    let lever_arm = contact_point - vec_to_glam(&body.location);
    linear + omega.cross(lever_arm)
}

/// Score in `[-1, 1]` measuring how strongly the contact occurred on this car's
/// front bumper toward `attack_normal`, combining local longitudinal contact
/// coordinates with nose alignment.
pub(super) fn front_bumper_alignment(
    body: &boxcars::RigidBody,
    hitbox: CarHitbox,
    contact_point: glam::Vec3,
    attack_normal: glam::Vec3,
) -> f32 {
    let car_pos = vec_to_glam(&body.location);
    let car_rot = quat_to_glam(&body.rotation);
    let hitbox_center = car_pos + car_rot * glam::Vec3::new(hitbox.offset, 0.0, hitbox.elevation);
    let hitbox_rot = car_rot * glam::Quat::from_rotation_y(hitbox.angle.to_radians());
    let local_contact = hitbox_rot.inverse() * (contact_point - hitbox_center);
    let half_length = (hitbox.length * 0.5).max(1.0);
    let local_x_norm = (local_contact.x / half_length).clamp(-1.0, 1.0);
    let nose_dot = (car_rot * glam::Vec3::X)
        .dot(attack_normal)
        .clamp(-1.0, 1.0);
    0.55 * local_x_norm + 0.45 * nose_dot
}

/// Upper bound on the distance from a car's rigid-body origin to any point on
/// its oriented hitbox.
#[inline]
pub(super) fn hitbox_origin_bounding_radius(hitbox: CarHitbox) -> f32 {
    glam::Vec3::new(hitbox.offset, 0.0, hitbox.elevation).length()
        + glam::Vec3::new(hitbox.length * 0.5, hitbox.width * 0.5, hitbox.height * 0.5).length()
}

#[inline]
fn hermite_position(
    p0: glam::Vec3,
    p1: glam::Vec3,
    m0: glam::Vec3,
    m1: glam::Vec3,
    u: f32,
) -> glam::Vec3 {
    let u2 = u * u;
    let u3 = u2 * u;
    let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
    let h10 = u3 - 2.0 * u2 + u;
    let h01 = -2.0 * u3 + 3.0 * u2;
    let h11 = u3 - u2;
    h00 * p0 + h10 * m0 + h01 * p1 + h11 * m1
}

/// Fast bounding-sphere broadphase check run before hashing/cloning `PlayerId`s
/// or executing OBB swept queries. Returns `false` only when neither the linear
/// sweep nor the cubic Hermite fallback in [`swept_car_hitbox_contact`] can
/// possibly reach a surface gap `<= max_gap`.
#[allow(clippy::too_many_arguments)]
pub(super) fn broadphase_could_contact(
    left_prev: &boxcars::RigidBody,
    left_curr: &boxcars::RigidBody,
    left_hitbox: CarHitbox,
    right_prev: &boxcars::RigidBody,
    right_curr: &boxcars::RigidBody,
    right_hitbox: CarHitbox,
    dt: f32,
    max_gap: f32,
) -> bool {
    let p_l0 = vec_to_glam(&left_prev.location);
    let p_l1 = vec_to_glam(&left_curr.location);
    let p_r0 = vec_to_glam(&right_prev.location);
    let p_r1 = vec_to_glam(&right_curr.location);

    let r_sum = hitbox_origin_bounding_radius(left_hitbox)
        + hitbox_origin_bounding_radius(right_hitbox)
        + 1.0;
    let d0 = p_l0 - p_r0;
    let dd = (p_l1 - p_l0) - (p_r1 - p_r0);
    let dd_sq = dd.length_squared();
    let t_star = if dd_sq > 1e-12 {
        (-d0.dot(dd) / dd_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let min_lin_dist = (d0 + dd * t_star).length();
    let lin_gap_lb = min_lin_dist - r_sum;
    if !lin_gap_lb.is_finite() || lin_gap_lb <= max_gap {
        return true;
    }
    // Hermite fallback only runs when linear `best_gap <= 90.0` and `dt > 0.015`.
    if lin_gap_lb <= 90.0 && dt > 0.015 {
        let ml0 = rigid_body_velocity(left_prev) * dt;
        let ml1 = rigid_body_velocity(left_curr) * dt;
        let mr0 = rigid_body_velocity(right_prev) * dt;
        let mr1 = rigid_body_velocity(right_curr) * dt;
        let threshold_sq = (r_sum + max_gap).max(0.0).powi(2);
        for u in [0.25_f32, 0.5, 0.75] {
            let pl = hermite_position(p_l0, p_l1, ml0, ml1, u);
            let pr = hermite_position(p_r0, p_r1, mr0, mr1, u);
            let dist_sq = (pl - pr).length_squared();
            if !dist_sq.is_finite() || dist_sq <= threshold_sq {
                return true;
            }
        }
    }
    false
}

/// Sweeps two oriented car hitboxes across `[prev_time, curr_time]` using linear
/// interpolation (plus cubic Hermite fallback for near-misses that curve around
/// a mid-frame rebound), returning exact witness contact points, OBB contact
/// normal, and sub-frame contact time.
#[allow(clippy::too_many_arguments)]
pub(super) fn swept_car_hitbox_contact(
    left_previous: &boxcars::RigidBody,
    left_current: &boxcars::RigidBody,
    left_hitbox: CarHitbox,
    right_previous: &boxcars::RigidBody,
    right_current: &boxcars::RigidBody,
    right_hitbox: CarHitbox,
    prev_time: f32,
    dt: f32,
) -> Option<SweptContactResult> {
    let p_l0 = vec_to_glam(&left_previous.location);
    let p_l1 = vec_to_glam(&left_current.location);
    let q_l0 = quat_to_glam(&left_previous.rotation);
    let q_l1 = quat_to_glam(&left_current.rotation);
    let p_r0 = vec_to_glam(&right_previous.location);
    let p_r1 = vec_to_glam(&right_current.location);
    let q_r0 = quat_to_glam(&right_previous.rotation);
    let q_r1 = quat_to_glam(&right_current.rotation);
    let r_sum = hitbox_origin_bounding_radius(left_hitbox)
        + hitbox_origin_bounding_radius(right_hitbox)
        + 1.0;

    let mut best_gap = f32::INFINITY;
    let mut best_fraction = 1.0_f32;
    let mut best_left = *left_current;
    let mut best_right = *right_current;
    let mut best_contact = None;
    enum LastSeparated {
        Evaluated(f32, crate::CarHitboxPairContact),
        Deferred(f32),
    }
    let mut last_separated: Option<LastSeparated> = None;

    for sample_index in 0..=BUMP_CONTACT_GAP_SAMPLES {
        let fraction = sample_index as f32 / BUMP_CONTACT_GAP_SAMPLES as f32;
        let pos_l = p_l0.lerp(p_l1, fraction);
        let pos_r = p_r0.lerp(p_r1, fraction);
        let gap_lb = (pos_l - pos_r).length() - r_sum;
        if best_gap.is_finite() && gap_lb.is_finite() && gap_lb >= best_gap {
            // `best_gap > 0.0` (we break as soon as `best_gap <= 0.0`), so this
            // sample is guaranteed separated and strictly worse than `best_gap`.
            last_separated = Some(LastSeparated::Deferred(fraction));
            continue;
        }
        let mut left_sample = *left_current;
        left_sample.location = glam_to_vec(&pos_l);
        left_sample.rotation = glam_to_quat(&q_l0.slerp(q_l1, fraction));
        let mut right_sample = *right_current;
        right_sample.location = glam_to_vec(&pos_r);
        right_sample.rotation = glam_to_quat(&q_r0.slerp(q_r1, fraction));
        let contact =
            car_hitbox_pair_contact(&left_sample, left_hitbox, &right_sample, right_hitbox)?;
        if contact.gap > 0.0 {
            last_separated = Some(LastSeparated::Evaluated(fraction, contact));
        }
        if contact.gap < best_gap {
            best_gap = contact.gap;
            best_fraction = fraction;
            best_left = left_sample;
            best_right = right_sample;
            best_contact = Some(contact);
            if best_gap <= 0.0 {
                // Bisect between the last separated sub-step and first overlap so
                // sub-frame contact time and contact normal reflect exact first touch
                // (avoiding deep-overlap thin-box Z-axis SAT flips).
                let resolved_separated = match last_separated {
                    Some(LastSeparated::Evaluated(f, c)) => Some((f, c)),
                    Some(LastSeparated::Deferred(f)) => {
                        let sep_l = interpolate_rigid_body_linear(left_previous, left_current, f);
                        let sep_r = interpolate_rigid_body_linear(right_previous, right_current, f);
                        car_hitbox_pair_contact(&sep_l, left_hitbox, &sep_r, right_hitbox)
                            .map(|c| (f, c))
                    }
                    None => None,
                };
                if let Some((mut lo_f, mut lo_c)) = resolved_separated {
                    let mut hi_f = fraction;
                    for _ in 0..4 {
                        let mid_f = 0.5 * (lo_f + hi_f);
                        let mid_l =
                            interpolate_rigid_body_linear(left_previous, left_current, mid_f);
                        let mid_r =
                            interpolate_rigid_body_linear(right_previous, right_current, mid_f);
                        if let Some(mid_c) =
                            car_hitbox_pair_contact(&mid_l, left_hitbox, &mid_r, right_hitbox)
                        {
                            if mid_c.gap > 0.0 {
                                lo_f = mid_f;
                                lo_c = mid_c;
                            } else {
                                hi_f = mid_f;
                                best_fraction = mid_f;
                                best_left = mid_l;
                                best_right = mid_r;
                                best_contact = Some(mid_c);
                            }
                        }
                    }
                    // Prefer the pre-penetration surface normal & contact witness from
                    // the final separated iterate right before first touch.
                    if let Some(c) = best_contact.as_mut() {
                        c.normal_left_to_right = lo_c.normal_left_to_right;
                        c.left_point = lo_c.left_point;
                        c.right_point = lo_c.right_point;
                    }
                }
                break;
            }
        }
    }

    // If linear interpolation saw a near miss (possible mid-frame bounce cutting
    // the corner), also sample cubic Hermite motion using pre/post velocities.
    if best_gap > 1.0 && best_gap <= 90.0 && dt > 0.015 {
        let ml0 = rigid_body_velocity(left_previous) * dt;
        let ml1 = rigid_body_velocity(left_current) * dt;
        let mr0 = rigid_body_velocity(right_previous) * dt;
        let mr1 = rigid_body_velocity(right_current) * dt;
        for fraction in [0.25_f32, 0.5, 0.75] {
            let pos_l = hermite_position(p_l0, p_l1, ml0, ml1, fraction);
            let pos_r = hermite_position(p_r0, p_r1, mr0, mr1, fraction);
            let gap_lb = (pos_l - pos_r).length() - r_sum;
            if gap_lb.is_finite() && gap_lb >= best_gap {
                continue;
            }
            let mut left_sample = *left_current;
            left_sample.location = glam_to_vec(&pos_l);
            left_sample.rotation = glam_to_quat(&q_l0.slerp(q_l1, fraction));
            let mut right_sample = *right_current;
            right_sample.location = glam_to_vec(&pos_r);
            right_sample.rotation = glam_to_quat(&q_r0.slerp(q_r1, fraction));
            if let Some(contact) =
                car_hitbox_pair_contact(&left_sample, left_hitbox, &right_sample, right_hitbox)
                && contact.gap < best_gap
            {
                best_gap = contact.gap;
                best_fraction = fraction;
                best_left = left_sample;
                best_right = right_sample;
                best_contact = Some(contact);
            }
        }
    }

    let contact = best_contact?;
    let pos_a = vec_to_glam(&best_left.location);
    let pos_b = vec_to_glam(&best_right.location);
    let normal_a_to_b =
        orient_contact_normal(contact.normal_left_to_right, p_l0, p_r0, pos_a, pos_b)?;

    Some(SweptContactResult {
        min_gap: best_gap,
        contact_time: prev_time + best_fraction * dt.max(0.0),
        normal_a_to_b,
        pos_a,
        pos_b,
        contact_point_a: contact.left_point,
        contact_point_b: contact.right_point,
        contact_body_a: best_left,
        contact_body_b: best_right,
    })
}

/// Ensures the geometric OBB contact normal points from A toward B without
/// getting inverted by post-impact pass-through, while preserving true lateral
/// normals on oblique side-swipes.
pub(super) fn orient_contact_normal(
    obb_normal: glam::Vec3,
    left_pre: glam::Vec3,
    right_pre: glam::Vec3,
    left_contact: glam::Vec3,
    right_contact: glam::Vec3,
) -> Option<glam::Vec3> {
    let pre_rel = right_pre - left_pre;
    let pre_len = pre_rel.length();
    if obb_normal.is_finite() && obb_normal.length_squared() > 0.5 {
        let mut n = obb_normal.normalize();
        // When two coplanar cars are already deeply overlapped (> ~36 uu hitbox
        // height), SAT's minimum-penetration axis can pick the thin Z face even
        // though the cars approached horizontally. Fall back to `pre_rel` there.
        let thin_box_z_artifact = pre_len > 1.0
            && n.z.abs() > 0.8
            && pre_rel.z.abs() < 20.0
            && glam::Vec2::new(pre_rel.x, pre_rel.y).length() > 30.0;
        if thin_box_z_artifact {
            return Some(pre_rel / pre_len);
        }
        if pre_len > 1.0 && n.dot(pre_rel) < -0.25 * pre_len {
            n = -n;
        }
        return Some(n);
    }
    if pre_len > 1.0 {
        return Some(pre_rel / pre_len);
    }
    let rel_contact = right_contact - left_contact;
    (rel_contact.length_squared() > 1.0).then(|| rel_contact.normalize())
}

/// Chooses a clean pre-contact baseline pair from rolling history, stepping
/// back 1–2 samples when the immediately preceding frame was already tightly
/// overlapping or already showed an impact velocity jump (including held
/// velocities on interpolated frames).
pub(super) fn select_pre_contact_pair<'a>(
    hist_a: &'a VecDeque<PlayerHistorySample>,
    hist_b: &'a VecDeque<PlayerHistorySample>,
) -> (&'a PlayerHistorySample, &'a PlayerHistorySample, bool) {
    let last_a = hist_a.back().expect("non-empty history");
    let last_b = hist_b.back().expect("non-empty history");

    let mut chosen_a = last_a;
    let mut chosen_b = last_b;
    let mut stepped_back = false;

    for back in 2..=3 {
        if hist_a.len() < back || hist_b.len() < back {
            break;
        }
        let cand_a = &hist_a[hist_a.len() - back];
        let cand_b = &hist_b[hist_b.len() - back];
        if last_a.time - cand_a.time > 0.095 || last_b.time - cand_b.time > 0.095 {
            break;
        }
        let gap_chosen = car_hitbox_pair_contact_gap(
            &chosen_a.rigid_body,
            chosen_a.hitbox,
            &chosen_b.rigid_body,
            chosen_b.hitbox,
        )
        .unwrap_or(f32::INFINITY);

        let prev_dv_a = (rigid_body_velocity(&chosen_a.rigid_body)
            - rigid_body_velocity(&cand_a.rigid_body))
        .length();
        let prev_dv_b = (rigid_body_velocity(&chosen_b.rigid_body)
            - rigid_body_velocity(&cand_b.rigid_body))
        .length();
        let already_impacting = gap_chosen <= 40.0 && prev_dv_a.max(prev_dv_b) >= 600.0;

        if gap_chosen <= 18.0 || already_impacting {
            chosen_a = cand_a;
            chosen_b = cand_b;
            stepped_back = true;
        } else {
            break;
        }
    }

    (chosen_a, chosen_b, stepped_back)
}

pub(super) fn estimate_smooth_ground_accel(
    history: &VecDeque<PlayerHistorySample>,
    pre_time: f32,
) -> glam::Vec3 {
    let Some(pre) = history
        .iter()
        .rev()
        .find(|s| (s.time - pre_time).abs() < 1e-4)
    else {
        return glam::Vec3::ZERO;
    };
    let pre_pos = vec_to_glam(&pre.rigid_body.location);
    let pre_vel = rigid_body_velocity(&pre.rigid_body);
    if !is_grounded(pre_pos, pre_vel) {
        return glam::Vec3::ZERO;
    }

    // Look ~0.03..0.14s before `pre_time` for a grounded baseline sample.
    let earlier = history.iter().rev().find(|s| {
        let dt = pre_time - s.time;
        (0.03..=0.14).contains(&dt)
    });
    let Some(earlier) = earlier else {
        return glam::Vec3::ZERO;
    };
    let earlier_pos = vec_to_glam(&earlier.rigid_body.location);
    let earlier_vel = rigid_body_velocity(&earlier.rigid_body);
    if !is_grounded(earlier_pos, earlier_vel) {
        return glam::Vec3::ZERO;
    }

    let dt = pre_time - earlier.time;
    if dt <= 1e-3 {
        return glam::Vec3::ZERO;
    }
    let mut accel = (pre_vel - earlier_vel) / dt;
    accel.z = 0.0;
    let mag = accel.length();
    if mag > CAR_MAX_SMOOTH_GROUND_ACCEL {
        accel *= CAR_MAX_SMOOTH_GROUND_ACCEL / mag;
    }
    accel
}

fn interpolate_rigid_body_linear(
    previous: &boxcars::RigidBody,
    current: &boxcars::RigidBody,
    fraction: f32,
) -> boxcars::RigidBody {
    let fraction = fraction.clamp(0.0, 1.0);
    let previous_position = vec_to_glam(&previous.location);
    let current_position = vec_to_glam(&current.location);
    let previous_rotation = quat_to_glam(&previous.rotation);
    let current_rotation = quat_to_glam(&current.rotation);

    let mut interpolated = *current;
    interpolated.location = glam_to_vec(&previous_position.lerp(current_position, fraction));
    interpolated.rotation = glam_to_quat(&previous_rotation.slerp(current_rotation, fraction));
    interpolated
}

/// Each car's largest velocity component toward the other along
/// `normal_a_to_b`, over the history samples back to the last one where the
/// pair was more than `BUMP_APPROACH_SEPARATION_GAP` apart (within
/// `BUMP_APPROACH_LOOKBACK_SECONDS`). A collision only pushes the cars apart,
/// so this is the pre-contact approach even when a velocity update lands a
/// sample before the swept contact.
pub(super) fn pre_contact_approaches(
    hist_a: &VecDeque<PlayerHistorySample>,
    hist_b: &VecDeque<PlayerHistorySample>,
    normal_a_to_b: glam::Vec3,
) -> Option<(f32, f32)> {
    let latest_time = hist_a.back()?.time;
    let mut approaches: Option<(f32, f32)> = None;
    for sample_a in hist_a.iter().rev() {
        if approaches.is_some() && latest_time - sample_a.time > BUMP_APPROACH_LOOKBACK_SECONDS {
            break;
        }
        let Some(sample_b) = hist_b
            .iter()
            .rev()
            .find(|sample| sample.time == sample_a.time)
        else {
            break;
        };
        let approach_a = rigid_body_velocity(&sample_a.rigid_body).dot(normal_a_to_b);
        let approach_b = -rigid_body_velocity(&sample_b.rigid_body).dot(normal_a_to_b);
        approaches = Some(approaches.map_or((approach_a, approach_b), |(a, b)| {
            (a.max(approach_a), b.max(approach_b))
        }));
        if car_hitbox_pair_contact_gap(
            &sample_a.rigid_body,
            sample_a.hitbox,
            &sample_b.rigid_body,
            sample_b.hitbox,
        )
        .is_some_and(|gap| gap > BUMP_APPROACH_SEPARATION_GAP)
        {
            break;
        }
    }
    approaches.filter(|(a, b)| a.is_finite() && b.is_finite())
}
