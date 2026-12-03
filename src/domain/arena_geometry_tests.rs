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
    assert!(arena.goal_line_y < arena.back_wall_y);
    assert_eq!(arena.attacking_goal_line_y(true), arena.goal_line_y);
    assert_eq!(arena.attacking_goal_line_y(false), -arena.goal_line_y);
}
