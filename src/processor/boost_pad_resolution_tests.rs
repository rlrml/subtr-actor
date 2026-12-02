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
