use super::*;

#[test]
fn resolved_boost_pads_picks_pad_id_deterministically_when_two_pads_share_index() {
    let layout = standard_soccar_boost_pad_layout();
    let pad_pos = layout[0].0;

    let mut state_a = BoostPadResolutionState::default();
    state_a.known_pad_indices.insert("pad_b".to_owned(), 0);
    state_a.known_pad_indices.insert("pad_a".to_owned(), 0);

    let mut state_b = BoostPadResolutionState::default();
    state_b.known_pad_indices.insert("pad_a".to_owned(), 0);
    state_b.known_pad_indices.insert("pad_b".to_owned(), 0);

    assert_eq!(state_a.resolved_boost_pads(), state_b.resolved_boost_pads());
    assert_eq!(
        state_a.resolved_boost_pads()[0].pad_id.as_deref(),
        Some("pad_a")
    );
    assert_eq!(
        state_a.resolved_boost_pads()[0].position,
        glam_to_vec(&pad_pos)
    );
}

#[test]
fn observe_pickup_refines_pad_index_as_additional_observations_arrive() {
    let layout = standard_soccar_boost_pad_layout();
    // Pick two adjacent small pads within matching distance of a midpoint.
    let (idx_a, pos_a) = layout
        .iter()
        .enumerate()
        .find(|(_, (_, size))| *size == BoostPadSize::Small)
        .map(|(idx, (pos, _))| (idx, *pos))
        .unwrap();
    let (idx_b, pos_b) = layout
        .iter()
        .enumerate()
        .filter(|(idx, (_, size))| *idx != idx_a && *size == BoostPadSize::Small)
        .min_by(|(_, (left, _)), (_, (right, _))| {
            left.distance(pos_a).total_cmp(&right.distance(pos_a))
        })
        .map(|(idx, (pos, _))| (idx, *pos))
        .unwrap();

    let mut state = BoostPadResolutionState::default();
    // First observation is noisy and lands slightly closer to pad A.
    state.observe_pickup("pad_x", pos_a);
    assert_eq!(state.known_pad_indices.get("pad_x"), Some(&idx_a));

    // Subsequent observations clearly cluster on pad B; resolution should refine.
    state.observe_pickup("pad_x", pos_b);
    state.observe_pickup("pad_x", pos_b);
    assert_eq!(state.known_pad_indices.get("pad_x"), Some(&idx_b));
}

#[test]
fn pickups_resolve_against_the_arenas_own_layout() {
    let layout =
        crate::boost_pad_locations::boost_pad_layout_for_arena(Some(&ArenaGeometry::HOOPS));
    let mut state = BoostPadResolutionState::for_layout(layout);
    // No standard Soccar pad lies within reach of this Hoops corner boost.
    state.observe_pickup("corner", glam::vec3(2150.0, 2900.0, 17.0));

    let resolved = state.resolved_boost_pads();
    assert_eq!(resolved.len(), 20);
    let corner = resolved
        .iter()
        .find(|pad| pad.pad_id.as_deref() == Some("corner"))
        .expect("the pickup should resolve to a Hoops pad");
    assert_eq!(corner.size, BoostPadSize::Big);
    assert_eq!((corner.position.x, corner.position.y), (2176.0, 2944.0));

    state.reset();
    assert_eq!(state.resolved_boost_pads().len(), 20);
    assert!(
        state
            .resolved_boost_pads()
            .iter()
            .all(|pad| pad.pad_id.is_none())
    );
}
