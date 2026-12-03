use super::*;

#[test]
fn standard_soccar_scales_field_distances_unchanged() {
    let arena = ArenaGeometry::STANDARD_SOCCAR;
    for distance in [0.0, 128.0, 1280.0, 2300.0, 4240.0, 5120.0] {
        assert_eq!(arena.scale_field_y(distance), distance);
        assert_eq!(arena.scale_field_x(distance), distance);
    }
    assert_eq!(arena.field_third_boundary_y(), 2300.0);
}

#[test]
fn field_distances_scale_to_the_arena() {
    let hoops = ArenaGeometry::HOOPS;
    assert!((hoops.scale_field_y(STANDARD_GOAL_LINE_Y) - hoops.back_wall_y).abs() < 1e-3);
    assert!((hoops.scale_field_x(STANDARD_ARENA_SIDE_WALL_X) - hoops.side_wall_x).abs() < 1e-3);

    let throwback = ArenaGeometry::THROWBACK_STADIUM;
    assert!((throwback.scale_field_y(STANDARD_GOAL_LINE_Y) - 4908.0).abs() < 1e-3);
}

fn spawn_zones_contain(
    zones: KickoffSpawnZones,
    center: f32,
    off_center: (f32, f32),
    diagonal: (f32, f32),
) {
    let classify = |(x, y): (f32, f32)| {
        if x <= zones.center_max_abs_x && y >= zones.center_min_abs_y {
            "center"
        } else if x <= zones.off_center_max_abs_x && y >= zones.off_center_min_abs_y {
            "off_center"
        } else if x >= zones.diagonal_min_abs_x && y <= zones.diagonal_max_abs_y {
            "diagonal"
        } else {
            "unknown"
        }
    };
    assert_eq!(classify((0.0, center)), "center");
    assert_eq!(classify(off_center), "off_center");
    assert_eq!(classify(diagonal), "diagonal");
}

#[test]
fn kickoff_spawn_zones_separate_each_arenas_spawns() {
    spawn_zones_contain(
        ArenaGeometry::STANDARD_SOCCAR.kickoff_spawn_zones(),
        4608.0,
        (256.0, 3840.0),
        (2048.0, 2560.0),
    );
    spawn_zones_contain(
        ArenaGeometry::HOOPS.kickoff_spawn_zones(),
        3200.0,
        (256.0, 2816.0),
        (1536.0, 3072.0),
    );
    spawn_zones_contain(
        ArenaGeometry::DROPSHOT.kickoff_spawn_zones(),
        4088.0,
        (256.0, 3576.0),
        (1867.0, 2379.0),
    );
    assert_eq!(
        ArenaGeometry::THROWBACK_STADIUM.kickoff_spawn_zones(),
        KickoffSpawnZones::STANDARD_SOCCAR
    );
}
