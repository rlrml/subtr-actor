use super::*;
use crate::arena_geometry::ArenaGeometry;
use crate::util::hash::HashSet;

#[test]
fn each_team_has_seventy_distinct_tiles_inside_the_arena() {
    let tiles = &*DROPSHOT_TILES;
    assert_eq!(tiles.len(), 140);
    assert_eq!(tiles.iter().filter(|tile| tile.team_is_team_0).count(), 70);
    let actor_numbers: HashSet<u16> = tiles.iter().map(|tile| tile.actor_number).collect();
    assert_eq!(actor_numbers.len(), 140);

    let arena = ArenaGeometry::DROPSHOT;
    for tile in tiles {
        assert_eq!(tile.y < 0.0, tile.team_is_team_0);
        // The arena is a hexagon whose side walls close in toward the end walls.
        let wall_x = arena.side_wall_x - tile.y.abs() * arena.corner_cut_x / arena.corner_cut_y;
        assert!(
            tile.x.abs() + DROPSHOT_TILE_SPACING_X / 2.0 < wall_x,
            "{tile:?}"
        );
        assert!(
            tile.y.abs() + DROPSHOT_TILE_CIRCUMRADIUS < arena.back_wall_y,
            "{tile:?}"
        );
    }
}

#[test]
fn level_actor_names_resolve_to_their_tile() {
    let index = dropshot_tile_index_for_actor_name("BreakOutActor_Platform_TA_116").unwrap();
    let tile = &DROPSHOT_TILES[index];
    assert_eq!((tile.x, tile.team_is_team_0), (-768.0, false));
    assert!((tile.y - 2788.3).abs() < 0.01);
    assert_eq!(
        dropshot_tile_index_for_actor_name("BreakOutActor_Platform_TA_2"),
        None
    );
    assert_eq!(
        dropshot_tile_index_for_actor_name("Ball_Breakout_TA_0"),
        None
    );
}

#[test]
fn tiles_along_midfield_are_cut_off_at_the_halfway_line() {
    let corner_count = |actor_number: u16| {
        let tile = DROPSHOT_TILES
            .iter()
            .find(|tile| tile.actor_number == actor_number)
            .unwrap();
        assert!(tile.outline.iter().all(|corner| corner[1] * tile.y >= 0.0));
        tile.outline.len()
    };
    assert_eq!(corner_count(169), 5);
    assert_eq!(corner_count(227), 5);
    assert_eq!(corner_count(116), 6);
}
