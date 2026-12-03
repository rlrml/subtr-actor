use super::*;

fn map_name_headers(map_name: &str) -> Vec<(String, HeaderProp)> {
    vec![("MapName".to_owned(), HeaderProp::Name(map_name.to_owned()))]
}

#[test]
fn map_names_resolve_regardless_of_case() {
    assert_eq!(
        ArenaGeometry::from_headers(&map_name_headers("throwbackstadium_P")),
        ArenaGeometry::THROWBACK_STADIUM
    );
    assert_eq!(
        ArenaGeometry::from_headers(&map_name_headers("Wasteland_Night_P")),
        ArenaGeometry::BADLANDS
    );
}

#[test]
fn unlisted_and_missing_maps_are_standard_soccar() {
    assert_eq!(
        ArenaGeometry::from_headers(&map_name_headers("Stadium_P")),
        ArenaGeometry::STANDARD_SOCCAR
    );
    assert_eq!(
        ArenaGeometry::from_headers(&[]),
        ArenaGeometry::STANDARD_SOCCAR
    );
}

#[test]
fn a_wider_arena_moves_the_wall_contact_band_outward() {
    let near_standard_side_wall = glam::Vec3::new(3700.0, 0.0, 500.0);
    assert!(ArenaGeometry::STANDARD_SOCCAR.is_on_wall(near_standard_side_wall));
    assert!(!ArenaGeometry::BADLANDS.is_on_wall(near_standard_side_wall));
    assert!(ArenaGeometry::BADLANDS.is_on_wall(glam::Vec3::new(4100.0, 0.0, 500.0)));
}

#[test]
fn the_goal_line_follows_a_free_standing_goal() {
    let arena = ArenaGeometry::THROWBACK_STADIUM;
    assert!(arena.goal_y() < arena.back_wall_y);
    assert_eq!(arena.attacking_goal_y(true), arena.goal_y());
    assert_eq!(arena.attacking_goal_y(false), -arena.goal_y());
}

#[test]
fn hoops_and_dropshot_maps_resolve_to_their_arenas() {
    for map_name in ["HoopsStadium_P", "hoopsStreet_p"] {
        assert_eq!(
            ArenaGeometry::from_headers(&map_name_headers(map_name)),
            ArenaGeometry::HOOPS
        );
    }
    assert_eq!(
        ArenaGeometry::from_headers(&map_name_headers("ShatterShot_P")),
        ArenaGeometry::DROPSHOT
    );
}

#[test]
fn dropshot_slanted_walls_run_to_midfield() {
    let arena = ArenaGeometry::DROPSHOT;
    let slant = glam::Vec3::new(0.866_025_4, 0.5, 0.0);
    let inside_slanted_wall = slant * (arena.back_wall_y - 100.0) + glam::Vec3::Z * 500.0;

    let (wall, outward, distance) = arena.nearest_wall(inside_slanted_wall);
    assert_eq!(wall, ArenaWall::Corner);
    assert!((outward - slant).length() < 1e-3, "{outward:?}");
    assert!((distance - 100.0).abs() < 0.5, "{distance}");
    assert!(arena.is_on_wall(inside_slanted_wall));

    // The same distance out along x is well inside the hexagon.
    let beside_midfield = glam::Vec3::new(4000.0, 0.0, 500.0);
    assert!(ArenaGeometry::STANDARD_SOCCAR.is_on_wall(beside_midfield));
    assert!(!arena.is_on_wall(beside_midfield));
}

#[test]
fn the_end_wall_has_no_opening_without_a_goal_mouth() {
    let low_and_central =
        |arena: &ArenaGeometry| glam::Vec3::new(0.0, arena.back_wall_y - 50.0, 300.0);
    let standard = ArenaGeometry::STANDARD_SOCCAR;
    assert!(!standard.is_on_wall(low_and_central(&standard)));
    assert!(ArenaGeometry::HOOPS.is_on_wall(low_and_central(&ArenaGeometry::HOOPS)));
}

#[test]
fn teams_attack_the_hoop_or_the_opposing_floor() {
    let hoops = ArenaGeometry::HOOPS;
    assert!((hoops.attacking_goal_y(true) - 3077.8).abs() < 0.1);
    assert_eq!(hoops.field_half_length_y(), hoops.back_wall_y);

    let dropshot = ArenaGeometry::DROPSHOT;
    assert_eq!(
        dropshot.attacking_goal_y(false),
        -dropshot.back_wall_y / 2.0
    );
}

#[test]
fn a_ball_dropping_through_the_rim_enters_the_hoop_its_team_attacks() {
    let arena = ArenaGeometry::HOOPS;
    let position = glam::Vec3::new(0.0, 2000.0, 800.0);
    let lob = glam::Vec3::new(0.0, 900.0, 300.0);

    assert!(arena.free_flight_enters_goal(true, position, lob, f32::INFINITY));
    assert!(!arena.free_flight_enters_goal(false, position, lob, f32::INFINITY));
    assert!(!arena.free_flight_enters_goal(true, position, lob, 1.0));

    let wide = glam::Vec3::new(700.0, 900.0, 300.0);
    assert!(!arena.free_flight_enters_goal(true, position, wide, f32::INFINITY));
}

#[test]
fn a_ball_can_reach_the_hoop_off_the_backboard_but_not_from_below() {
    let arena = ArenaGeometry::HOOPS;
    let off_the_backboard = glam::Vec3::new(0.0, 1200.0, 300.0);
    assert!(arena.free_flight_enters_goal(
        true,
        glam::Vec3::new(0.0, 2000.0, 800.0),
        off_the_backboard,
        f32::INFINITY
    ));

    let up_through_the_net = glam::Vec3::new(0.0, 300.0, 1200.0);
    assert!(!arena.free_flight_enters_goal(
        true,
        glam::Vec3::new(0.0, 2500.0, 100.0),
        up_through_the_net,
        f32::INFINITY
    ));
}

#[test]
fn free_flight_into_a_goal_mouth_accounts_for_the_drop() {
    let arena = ArenaGeometry::STANDARD_SOCCAR;
    let position = glam::Vec3::new(0.0, 3000.0, 600.0);
    let flat = glam::Vec3::new(0.0, 2000.0, 0.0);
    assert!(arena.free_flight_enters_goal(true, position, flat, f32::INFINITY));

    let rising_over_the_bar = glam::Vec3::new(0.0, 2000.0, 700.0);
    assert!(!arena.free_flight_enters_goal(true, position, rising_over_the_bar, f32::INFINITY));
    assert!(!arena.free_flight_enters_goal(false, position, flat, f32::INFINITY));
}

#[test]
fn dropshot_has_no_goal_to_fly_into() {
    assert!(!ArenaGeometry::DROPSHOT.free_flight_enters_goal(
        true,
        glam::Vec3::new(0.0, 1000.0, 800.0),
        glam::Vec3::new(0.0, 500.0, -500.0),
        f32::INFINITY
    ));
}

#[test]
fn wall_joints_are_rounded_by_each_arenas_own_radius() {
    // Halfway round a joint the wall sits inside the corner the flat walls
    // would make by `radius * (1 / cos(turn / 2) - 1)`.
    let assert_rounded = |arena: &ArenaGeometry, corner: glam::Vec2, outward: f32, turn: f32| {
        let outward = glam::Vec2::new(outward.cos(), outward.sin());
        let rounding = arena.side_joint_radius * (1.0 / (turn / 2.0).cos() - 1.0);
        let (_, normal, distance) = arena.nearest_wall((corner - outward * 400.0).extend(500.0));
        assert!((distance - (400.0 - rounding)).abs() < 1.0, "{distance}");
        assert!((normal.truncate() - outward).length() < 1e-3, "{normal}");
    };

    // Dropshot's slanted walls meet on the halfway line, turning 60°.
    let dropshot = ArenaGeometry::DROPSHOT;
    assert_rounded(
        &dropshot,
        glam::Vec2::new(dropshot.side_wall_x, 0.0),
        0.0,
        60f32.to_radians(),
    );

    // Hoops turns 45° from a side wall into a corner wall.
    let hoops = ArenaGeometry::HOOPS;
    assert_rounded(
        &hoops,
        glam::Vec2::new(hoops.side_wall_x, hoops.back_wall_y - hoops.corner_cut_y),
        22.5f32.to_radians(),
        45f32.to_radians(),
    );
}

#[test]
fn badlands_wall_rides_sit_on_its_bowed_side_walls() {
    // Car pivots from recorded Badlands wall rides, with the wall's outward
    // direction there (degrees from +x). A riding car's pivot is ~17uu off
    // the wall.
    let rides = [
        ((4508.0, 710.0, 717.0), 3.0),
        ((4165.0, 3042.0, 615.0), 14.3),
        ((3715.0, 4214.0, 845.0), 28.9),
        ((3388.0, 4674.0, 810.0), 43.7),
        ((3028.0, 4967.0, 679.0), 60.0),
        ((1407.0, 5103.0, 482.0), 89.5),
    ];
    let arena = ArenaGeometry::BADLANDS;
    for ((x, y, z), wall_degrees) in rides {
        let position = glam::Vec3::new(x, y, z);
        let (_, normal, distance) = arena.nearest_wall(position);
        assert!((distance - 17.0).abs() < 40.0, "{position}: {distance}");
        let degrees = normal.y.atan2(normal.x).to_degrees();
        assert!(
            (degrees - wall_degrees).abs() < 6.0,
            "{position}: {degrees}"
        );
        assert!(arena.is_on_wall(position), "{position}");
    }
}
