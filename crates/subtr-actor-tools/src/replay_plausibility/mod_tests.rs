use super::*;

fn rigid_body(
    location: [f32; 3],
    linear_velocity: Option<[f32; 3]>,
    rotation: [f32; 4],
) -> boxcars::RigidBody {
    boxcars::RigidBody {
        sleeping: false,
        location: boxcars::Vector3f {
            x: location[0],
            y: location[1],
            z: location[2],
        },
        rotation: boxcars::Quaternion {
            x: rotation[0],
            y: rotation[1],
            z: rotation[2],
            w: rotation[3],
        },
        linear_velocity: linear_velocity.map(|v| boxcars::Vector3f {
            x: v[0],
            y: v[1],
            z: v[2],
        }),
        angular_velocity: None,
    }
}

#[test]
fn add_pair_ignores_zero_and_negative_dt_without_div_by_zero() {
    let mut acc = RigidBodyPlausibilityAccumulator::default();
    let prev = rigid_body(
        [0.0, 0.0, 92.75],
        Some([1000.0, 0.0, 0.0]),
        [0.0, 0.0, 0.0, 1.0],
    );
    let curr = rigid_body(
        [50.0, 0.0, 92.75],
        Some([1000.0, 0.0, 0.0]),
        [0.0, 0.0, 0.5, 0.866],
    );

    acc.add_pair(1.0, &prev, 1.0, &curr);
    acc.add_pair(2.0, &prev, 1.5, &curr);
    acc.add_pair(1.0, &prev, f32::NAN, &curr);

    let report = acc.finish();
    assert_eq!(report.motion_pair_count, 0);
    assert_eq!(report.rotation_pair_count, 0);
    assert_eq!(report.max_orientation_speed, 0.0);
}

#[test]
fn nan_location_velocity_and_rotation_fail_plausibility_bounds() {
    let mut loc_acc = RigidBodyPlausibilityAccumulator::default();
    loc_acc.add_sample(&rigid_body(
        [100.0, 200.0, 92.75],
        Some([500.0, 0.0, 0.0]),
        [0.0, 0.0, 0.0, 1.0],
    ));
    loc_acc.add_sample(&rigid_body(
        [f32::NAN, 0.0, 92.75],
        Some([500.0, 0.0, 0.0]),
        [0.0, 0.0, 0.0, 1.0],
    ));
    let loc_report = loc_acc.finish();
    assert!(!loc_report.location_bounds_plausible());
    assert!(!loc_report.field_bounds_plausible());
    assert!(loc_report.linear_speed_bounds_plausible());

    let mut vel_acc = RigidBodyPlausibilityAccumulator::default();
    vel_acc.add_sample(&rigid_body(
        [100.0, 200.0, 92.75],
        Some([500.0, f32::NAN, 0.0]),
        [0.0, 0.0, 0.0, 1.0],
    ));
    let vel_report = vel_acc.finish();
    assert!(vel_report.location_bounds_plausible());
    assert!(!vel_report.linear_speed_bounds_plausible());
    assert!(!vel_report.field_bounds_plausible());

    let mut rot_acc = RigidBodyPlausibilityAccumulator::default();
    rot_acc.add_sample(&rigid_body(
        [0.0, 0.0, 92.75],
        Some([0.0, 0.0, 0.0]),
        [0.0, 0.0, 0.0, f32::NAN],
    ));
    let rot_report = rot_acc.finish();
    assert!(!rot_report.quaternion_norms_plausible());
}
