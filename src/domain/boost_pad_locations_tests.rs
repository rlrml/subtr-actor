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
    let assert_inside_arena = |arena: &ArenaGeometry| {
        let layout = boost_pad_layout_for_arena(Some(arena));
        for (position, _) in layout {
            let (_, _, wall_distance) = arena.nearest_wall(*position);
            assert!(
                wall_distance > 0.0,
                "pad {position:?} should sit inside arena walls (distance={wall_distance})"
            );
            assert!(
                position.z >= arena.floor_z_at(position.x, position.y)
                    && position.z < arena.ceiling_z,
                "pad {position:?} should sit above local floor {}",
                arena.floor_z_at(position.x, position.y)
            );
        }
    };

    for standard in [
        ArenaGeometry::STANDARD_SOCCAR,
        ArenaGeometry::BADLANDS,
        ArenaGeometry::ARCTAGON,
        ArenaGeometry::OCTAGON,
    ] {
        assert_eq!(count(Some(&standard), BoostPadSize::Small), 28);
        assert_eq!(count(Some(&standard), BoostPadSize::Big), 6);
        assert_inside_arena(&standard);
    }

    let pillars = ArenaGeometry::PILLARS;
    assert_eq!(count(Some(&pillars), BoostPadSize::Small), 30);
    assert_eq!(count(Some(&pillars), BoostPadSize::Big), 6);
    assert_inside_arena(&pillars);

    let double_goal = ArenaGeometry::DOUBLE_GOAL;
    assert_eq!(count(Some(&double_goal), BoostPadSize::Small), 26);
    assert_eq!(count(Some(&double_goal), BoostPadSize::Big), 6);
    assert_inside_arena(&double_goal);

    let throwback = ArenaGeometry::THROWBACK_STADIUM;
    assert_eq!(count(Some(&throwback), BoostPadSize::Small), 36);
    assert_eq!(count(Some(&throwback), BoostPadSize::Big), 8);
    assert_inside_arena(&throwback);

    let tokyo = ArenaGeometry::TOKYO_UNDERPASS;
    assert_eq!(count(Some(&tokyo), BoostPadSize::Small), 38);
    assert_eq!(count(Some(&tokyo), BoostPadSize::Big), 6);
    assert_inside_arena(&tokyo);

    let hoops = ArenaGeometry::HOOPS;
    assert_eq!(count(Some(&hoops), BoostPadSize::Small), 14);
    assert_eq!(count(Some(&hoops), BoostPadSize::Big), 6);
    assert_inside_arena(&hoops);

    assert!(boost_pad_layout_for_arena(Some(&ArenaGeometry::DROPSHOT)).is_empty());
    assert!(boost_pad_layout_for_arena(None).is_empty());
}
