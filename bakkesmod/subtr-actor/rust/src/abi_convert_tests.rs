use super::*;

const DEGREES: f32 = 32768.0 / 180.0;
const ZERO: SaVec3 = SaVec3 {
    x: 0.0,
    y: 0.0,
    z: 0.0,
};

fn vec(x: f32, y: f32, z: f32) -> SaVec3 {
    SaVec3 { x, y, z }
}

fn body_at(location: SaVec3, pitch: f32, yaw: f32, roll: f32) -> SaRigidBody {
    rigid_body_from_unreal(
        location,
        (pitch * DEGREES).round() as i32,
        (yaw * DEGREES).round() as i32,
        (roll * DEGREES).round() as i32,
        ZERO,
        ZERO,
    )
}

/// Forward, right, and up the way the detectors derive them from a replay rotation.
fn axes(body: SaRigidBody) -> [glam::Vec3; 3] {
    let rotation = subtr_actor::util::geometry::quat_to_glam(&quat(body.rotation));
    [
        rotation * glam::Vec3::X,
        rotation * glam::Vec3::Y,
        rotation * glam::Vec3::Z,
    ]
}

fn assert_axes(body: SaRigidBody, forward: [f32; 3], right: [f32; 3], up: [f32; 3]) {
    let actual = axes(body);
    for (name, actual, expected) in [
        ("forward", actual[0], forward),
        ("right", actual[1], right),
        ("up", actual[2], up),
    ] {
        let expected = glam::Vec3::from_array(expected);
        assert!(
            actual.distance(expected) < 0.02,
            "{name}: expected {expected}, got {actual}"
        );
    }
}

// Unreal's world is left-handed: a car facing +y has its right side toward -x.
#[test]
fn rotator_poses_match_replay_axes() {
    assert_axes(
        body_at(ZERO, 0.0, 90.0, 0.0),
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
    );
    assert_axes(
        body_at(ZERO, 0.0, 90.0, 180.0),
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
    );
    assert_axes(
        body_at(ZERO, 90.0, 0.0, 0.0),
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
    );
    // Positive roll lowers the right side: wheels toward +x.
    assert_axes(
        body_at(ZERO, 0.0, 90.0, 90.0),
        [0.0, 1.0, 0.0],
        [0.0, 0.0, -1.0],
        [-1.0, 0.0, 0.0],
    );
    assert_axes(
        body_at(ZERO, 0.0, 90.0, -90.0),
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0],
    );
}

// Rotators the game reported for a car it had driven up each wall.
#[test]
fn game_wall_rides_are_wall_contact() {
    let side_wall = body_at(vec(4079.0, 0.0, 717.3), 89.5, 0.0, 0.0);
    assert_axes(
        side_wall,
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
    );
    let end_wall = body_at(vec(2498.4, 5103.0, 538.1), 89.4, 109.0, 19.0);
    assert!(axes(end_wall)[2].distance(glam::Vec3::NEG_Y) < 0.02);

    for body in [side_wall, end_wall] {
        assert!(
            subtr_actor::stats::wall_aerial_surface_contact(&rigid_body(body)).is_some(),
            "{body:?}"
        );
    }
}

// One game tick of a right roll at yaw 30: the reported spin must match the
// rotation change and arrive in replay units.
#[test]
fn angular_velocity_matches_rotation_change() {
    let before = body_at(ZERO, 0.0, 30.0, 21.0);
    let after = rigid_body_from_unreal(
        ZERO,
        0,
        (30.0 * DEGREES).round() as i32,
        (23.3 * DEGREES).round() as i32,
        ZERO,
        vec(-3.60, -2.08, 0.0),
    );
    let dt = 0.0095;

    let q0 = subtr_actor::util::geometry::quat_to_glam(&quat(before.rotation));
    let q1 = subtr_actor::util::geometry::quat_to_glam(&quat(after.rotation));
    let (axis, angle) = (q1 * q0.inverse()).to_axis_angle();
    let finite_difference = axis * angle / dt;

    let reported = glam::Vec3::new(
        after.angular_velocity.x,
        after.angular_velocity.y,
        after.angular_velocity.z,
    ) / 100.0;
    assert!(finite_difference.normalize().dot(reported.normalize()) > 0.99);
    assert!((reported.length() / finite_difference.length() - 1.0).abs() < 0.15);
}
