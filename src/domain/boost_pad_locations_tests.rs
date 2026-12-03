use super::*;

#[test]
fn pad_position_estimate_ignores_nonfinite_samples() {
    let mut estimate = PadPositionEstimate::default();
    for invalid in [f32::NAN, f32::from_bits(0xffc0_0000), f32::INFINITY] {
        estimate.observe(glam::Vec3::splat(invalid));
    }
    assert_eq!(estimate.mean(), None);
    estimate.observe(glam::vec3(10.0, 20.0, 30.0));
    assert_eq!(estimate.mean(), Some(glam::vec3(10.0, 20.0, 30.0)));
}

#[test]
fn each_arena_kind_has_its_own_pad_layout() {
    let count = |arena: Option<&ArenaGeometry>, size: BoostPadSize| {
        boost_pad_layout_for_arena(arena)
            .iter()
            .filter(|(_, pad_size)| *pad_size == size)
            .count()
    };

    let soccar = Some(&ArenaGeometry::THROWBACK_STADIUM);
    assert_eq!(count(soccar, BoostPadSize::Small), 28);
    assert_eq!(count(soccar, BoostPadSize::Big), 6);

    let hoops = Some(&ArenaGeometry::HOOPS);
    assert_eq!(count(hoops, BoostPadSize::Small), 14);
    assert_eq!(count(hoops, BoostPadSize::Big), 6);
    for (position, _) in boost_pad_layout_for_arena(hoops) {
        assert!(position.x.abs() < ArenaGeometry::HOOPS.side_wall_x);
        assert!(position.y.abs() < ArenaGeometry::HOOPS.back_wall_y);
    }

    assert!(boost_pad_layout_for_arena(Some(&ArenaGeometry::DROPSHOT)).is_empty());
    assert!(boost_pad_layout_for_arena(None).is_empty());
}
