use super::*;

impl<'a> ReplayProcessor<'a> {
    /// Records the Dropshot floor tiles whose damage state changed. Keyframes
    /// repeat every tile's state, so only changes are kept.
    pub(crate) fn update_dropshot_tile_events(
        &mut self,
        frame: &boxcars::Frame,
        frame_index: usize,
    ) {
        let Some(damage_state_key) = self.cached_object_ids.dropshot_tile_damage_state else {
            return;
        };
        for update in frame
            .updated_actors
            .iter()
            .filter(|update| update.object_id == damage_state_key)
        {
            let boxcars::Attribute::DamageState(damage) = &update.attribute else {
                continue;
            };
            let Some(state) = DropshotTileState::from_replay_value(damage.tile_state) else {
                continue;
            };
            let Some(tile) = self
                .get_actor_instance_name(&update.actor_id)
                .ok()
                .and_then(|name| dropshot_tile_index_for_actor_name(&name))
            else {
                continue;
            };
            let previous = self
                .dropshot_tile_states
                .insert(tile, state)
                .unwrap_or(DropshotTileState::Intact);
            if previous != state {
                self.dropshot_tile_events.push(DropshotTileEvent {
                    time: frame.time,
                    frame: frame_index,
                    tile,
                    state,
                });
            }
        }
    }
}
