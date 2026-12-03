use super::*;

fn car_contact(value: f32) -> Option<ArenaExtent> {
    Some(ArenaExtent {
        value,
        evidence: ArenaExtentEvidence::CarContact,
        samples: 100,
    })
}

#[test]
fn measurements_within_tolerance_keep_the_exact_known_arena() {
    let estimate = ArenaGeometryEstimate {
        floor_z: car_contact(0.4),
        ceiling_z: car_contact(2050.4),
        side_wall_x: car_contact(4094.7),
        back_wall_y: car_contact(5108.3),
        corner_wall_offset: car_contact(5696.0),
        ..Default::default()
    };

    assert_eq!(
        estimate.refine(ArenaGeometry::STANDARD_SOCCAR),
        ArenaGeometry::STANDARD_SOCCAR
    );
}

#[test]
fn a_moved_wall_replaces_the_known_one_and_carries_its_corner_along() {
    let estimate = ArenaGeometryEstimate {
        side_wall_x: car_contact(4539.0),
        back_wall_y: car_contact(5117.0),
        ..Default::default()
    };

    let refined = estimate.refine(ArenaGeometry::STANDARD_SOCCAR);

    assert_eq!(
        refined,
        ArenaGeometry {
            side_wall_x: 4539.0,
            ..ArenaGeometry::STANDARD_SOCCAR
        }
    );
    assert!(refined.corner_wall_offset() > ArenaGeometry::STANDARD_SOCCAR.corner_wall_offset());
}

#[test]
fn a_ball_envelope_can_only_push_a_wall_outward() {
    let envelope = |value| {
        Some(ArenaExtent {
            value,
            evidence: ArenaExtentEvidence::BallEnvelope,
            samples: 1000,
        })
    };
    let short_of_the_wall = ArenaGeometryEstimate {
        side_wall_x: envelope(3500.0),
        ..Default::default()
    };
    let past_the_wall = ArenaGeometryEstimate {
        side_wall_x: envelope(4900.0),
        ..Default::default()
    };

    assert_eq!(
        short_of_the_wall
            .refine(ArenaGeometry::STANDARD_SOCCAR)
            .side_wall_x,
        ArenaGeometry::STANDARD_SOCCAR.side_wall_x
    );
    assert_eq!(
        past_the_wall
            .refine(ArenaGeometry::STANDARD_SOCCAR)
            .side_wall_x,
        4900.0
    );
}
