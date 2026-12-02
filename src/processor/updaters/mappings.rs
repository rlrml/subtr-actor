use super::*;

struct MappingUpdateContext {
    car_type_object_id: boxcars::ObjectId,
    boost_type_object_id: boxcars::ObjectId,
    dodge_type_object_id: boxcars::ObjectId,
    jump_type_object_id: boxcars::ObjectId,
    double_jump_type_object_id: boxcars::ObjectId,
    unique_id_object_id: boxcars::ObjectId,
    team_object_id: boxcars::ObjectId,
    bot_object_id: Option<boxcars::ObjectId>,
    client_loadouts_object_id: Option<boxcars::ObjectId>,
    player_replication_object_id: boxcars::ObjectId,
    vehicle_object_id: boxcars::ObjectId,
    camera_settings_pri_object_id: Option<boxcars::ObjectId>,
    camera_settings_profile_object_id: Option<boxcars::ObjectId>,
}

fn synthetic_player_id(actor_id: boxcars::ActorId) -> PlayerId {
    let actor_id = u32::try_from(actor_id.0).unwrap_or(0);
    boxcars::RemoteId::SplitScreen(u32::MAX - actor_id)
}

impl<'a> ReplayProcessor<'a> {
    fn mapping_update_context(&self) -> SubtrActorResult<MappingUpdateContext> {
        let cached = &self.cached_object_ids;
        if cached.player_types.is_empty() {
            return SubtrActorError::new_result(SubtrActorErrorVariant::ObjectIdNotFound {
                name: PLAYER_TYPE,
            });
        }
        let car_type_object_id = self.required_cached_object_id(cached.car_type, CAR_TYPE)?;
        let boost_type_object_id = self.required_cached_object_id(cached.boost_type, BOOST_TYPE)?;
        let dodge_type_object_id = self.required_cached_object_id(cached.dodge_type, DODGE_TYPE)?;
        let jump_type_object_id = self.required_cached_object_id(cached.jump_type, JUMP_TYPE)?;
        let double_jump_type_object_id =
            self.required_cached_object_id(cached.double_jump_type, DOUBLE_JUMP_TYPE)?;
        let unique_id_object_id =
            self.required_cached_object_id(cached.unique_id, UNIQUE_ID_KEY)?;
        let team_object_id = self.required_cached_object_id(cached.team, TEAM_KEY)?;
        let player_replication_object_id =
            self.required_cached_object_id(cached.player_replication, PLAYER_REPLICATION_KEY)?;
        let vehicle_object_id = self.required_cached_object_id(cached.vehicle, VEHICLE_KEY)?;

        Ok(MappingUpdateContext {
            car_type_object_id,
            boost_type_object_id,
            dodge_type_object_id,
            jump_type_object_id,
            double_jump_type_object_id,
            unique_id_object_id,
            team_object_id,
            bot_object_id: cached.bot,
            client_loadouts_object_id: cached.client_loadouts,
            player_replication_object_id,
            vehicle_object_id,
            camera_settings_pri_object_id: cached.camera_settings_pri,
            camera_settings_profile_object_id: cached.camera_settings_profile,
        })
    }

    /// This method is responsible for updating various mappings that are used
    /// to track and link different actors in the replay.
    ///
    /// The replay data is a stream of [`boxcars::Frame`] objects that contain
    /// information about the game at a specific point in time. These frames
    /// contain updates for different actors, and the goal of this method is to
    /// maintain and update the mappings for these actors as they are
    /// processed.
    ///
    /// The method loops over each `updated_actors` field in the
    /// [`boxcars::Frame`]. For each updated actor, it checks whether the
    /// actor's object ID matches the object ID of various keys in the actor
    /// state. If a match is found, the corresponding map is updated with a new
    /// entry linking the actor ID to the value of the attribute in the replay
    /// frame.
    ///
    /// The mappings updated are:
    /// - `player_to_actor_id`: maps a player's [`boxcars::UniqueId`] to their actor ID.
    /// - `player_to_team`: maps a player's actor ID to their team actor ID.
    /// - `player_to_car`: maps a player's actor ID to their car actor ID.
    /// - `car_to_player`: maps a car's actor ID to the player's actor ID (persists after car destruction).
    /// - `car_to_boost`: maps a car's actor ID to its associated boost actor ID.
    /// - `car_to_dodge`: maps a car's actor ID to its associated dodge actor ID.
    /// - `car_to_jump`: maps a car's actor ID to its associated jump actor ID.
    /// - `car_to_double_jump`: maps a car's actor ID to its associated double jump actor ID.
    ///
    /// Some links support an optional *skip value*: when the update's value equals the
    /// skip value, the map is not updated. This is used for `car_to_player` with skip
    /// value [`ActorId(-1)`](boxcars::ActorId). On demolition frames the replay can set
    /// the victim car's `Engine.Pawn:PlayerReplicationInfo` link to `-1`; if we applied
    /// that update we would overwrite the existing car-to-player mapping and lose the
    /// victim's identity when building demolish info. Skipping the `-1` update keeps
    /// the last valid mapping so victim lookup still succeeds.
    ///
    /// Be careful with directionality here: `player_to_car` is `player actor -> car
    /// actor`, while `car_to_player` must remain `car actor -> player actor`. Demolish
    /// payloads resolve through `get_player_id_from_car_id`, so reversing `car_to_player`
    /// breaks demolition extraction even when the replay contains valid demolish events.
    ///
    /// The function also handles the deletion of actors. When an actor is
    /// deleted, the function removes the actor's ID from the `player_to_car`
    /// mapping.
    pub(crate) fn update_mappings(&mut self, frame: &boxcars::Frame) -> SubtrActorResult<()> {
        // Preserve deletion-frame lookups and bootstrap links until an id is reused.
        self.deleted_mapping_actor_ids.extend(&frame.deleted_actors);
        for actor in &frame.new_actors {
            if self.deleted_mapping_actor_ids.remove(&actor.actor_id) {
                self.clear_actor_mappings(actor.actor_id);
            }
        }
        let ctx = self.mapping_update_context()?;

        if !frame.deleted_actors.is_empty() {
            for links in [
                &mut self.car_to_boost,
                &mut self.car_to_dodge,
                &mut self.car_to_jump,
                &mut self.car_to_double_jump,
            ] {
                links.retain(|car, component| {
                    !frame.deleted_actors.contains(car) && !frame.deleted_actors.contains(component)
                });
            }
        }

        for actor_id in frame.deleted_actors.iter() {
            if let Some(car_id) = self.player_to_car.remove(actor_id) {
                log::info!("Player actor {actor_id:?} deleted, car id: {car_id:?}.");
            }
        }

        for update in frame.updated_actors.iter() {
            let actor_object_id = self
                .actor_state
                .actor_states
                .get(&update.actor_id)
                .map(|state| state.object_id);
            let is_player_actor = actor_object_id
                .is_some_and(|oid| self.cached_object_ids.player_types.contains(&oid));

            match update.object_id {
                object_id if object_id == ctx.unique_id_object_id && is_player_actor => {
                    let unique_id =
                        attribute_match!(&update.attribute, boxcars::Attribute::UniqueId)?;
                    self.insert_player_actor_id(unique_id.remote_id.clone(), update.actor_id);
                }
                object_id if object_id == ctx.team_object_id && is_player_actor => {
                    let active_actor =
                        attribute_match!(&update.attribute, boxcars::Attribute::ActiveActor)?;
                    if active_actor.actor != boxcars::ActorId(-1) {
                        self.player_to_team
                            .insert(update.actor_id, active_actor.actor);
                    }
                }
                object_id if Some(object_id) == ctx.bot_object_id && is_player_actor => {
                    let is_bot = *attribute_match!(&update.attribute, boxcars::Attribute::Boolean)?;
                    if is_bot {
                        self.ensure_synthetic_player_id(update.actor_id);
                    }
                }
                object_id
                    if Some(object_id) == ctx.client_loadouts_object_id && is_player_actor =>
                {
                    let loadout =
                        attribute_match!(&update.attribute, boxcars::Attribute::TeamLoadout)?;
                    self.player_actor_to_loadout
                        .insert(update.actor_id, **loadout);
                }
                object_id
                    if object_id == ctx.player_replication_object_id
                        && actor_object_id == Some(ctx.car_type_object_id) =>
                {
                    let active_actor =
                        attribute_match!(&update.attribute, boxcars::Attribute::ActiveActor)?;
                    if active_actor.actor != boxcars::ActorId(-1) {
                        self.player_to_car
                            .insert(active_actor.actor, update.actor_id);
                        self.car_to_player
                            .insert(update.actor_id, active_actor.actor);
                        // Offline local drivers can own a car without ever replicating UniqueId.
                        if self.game_type_details.game_type == ReplayGameType::Offline {
                            self.ensure_synthetic_player_id(active_actor.actor);
                        }
                    }
                }
                // The two camera-settings attributes only ever appear on
                // `TAGame.CameraSettingsActor_TA` actors, so matching on the
                // attribute object id alone is sufficient. The two updates can
                // arrive in either order (and a player can edit settings
                // mid-match), so both arms re-resolve the player link.
                object_id if Some(object_id) == ctx.camera_settings_pri_object_id => {
                    let active_actor =
                        attribute_match!(&update.attribute, boxcars::Attribute::ActiveActor)?;
                    if active_actor.actor != boxcars::ActorId(-1) {
                        self.camera_settings_actor_to_player_actor
                            .insert(update.actor_id, active_actor.actor);
                        self.player_actor_to_camera_settings_actor
                            .insert(active_actor.actor, update.actor_id);
                        if let Some(settings) = self
                            .camera_settings_actor_to_settings
                            .get(&update.actor_id)
                            .copied()
                        {
                            self.player_actor_to_camera_settings
                                .insert(active_actor.actor, settings);
                        }
                    } else if let Some(previous_player_actor) = self
                        .camera_settings_actor_to_player_actor
                        .remove(&update.actor_id)
                        && self
                            .player_actor_to_camera_settings_actor
                            .get(&previous_player_actor)
                            == Some(&update.actor_id)
                    {
                        self.player_actor_to_camera_settings_actor
                            .remove(&previous_player_actor);
                    }
                }
                object_id if Some(object_id) == ctx.camera_settings_profile_object_id => {
                    let cam_settings =
                        attribute_match!(&update.attribute, boxcars::Attribute::CamSettings)?;
                    let settings = PlayerCameraSettings::from(cam_settings.as_ref());
                    self.camera_settings_actor_to_settings
                        .insert(update.actor_id, settings);
                    if let Some(player_actor_id) = self
                        .camera_settings_actor_to_player_actor
                        .get(&update.actor_id)
                        .copied()
                    {
                        self.player_actor_to_camera_settings
                            .insert(player_actor_id, settings);
                    }
                }
                object_id if object_id == ctx.vehicle_object_id => {
                    let links = if actor_object_id == Some(ctx.boost_type_object_id) {
                        Some(&mut self.car_to_boost)
                    } else if actor_object_id == Some(ctx.dodge_type_object_id) {
                        Some(&mut self.car_to_dodge)
                    } else if actor_object_id == Some(ctx.jump_type_object_id) {
                        Some(&mut self.car_to_jump)
                    } else if actor_object_id == Some(ctx.double_jump_type_object_id) {
                        Some(&mut self.car_to_double_jump)
                    } else {
                        None
                    };
                    if let Some(links) = links {
                        let active_actor =
                            attribute_match!(&update.attribute, boxcars::Attribute::ActiveActor)?;
                        links.retain(|_, component| *component != update.actor_id);
                        if active_actor.actor != boxcars::ActorId(-1) {
                            links.insert(active_actor.actor, update.actor_id);
                        }
                    }
                }
                _ => {}
            }
        }

        self.sync_player_order_from_known_mappings();

        Ok(())
    }

    fn ensure_synthetic_player_id(&mut self, actor: boxcars::ActorId) {
        if !self.player_to_actor_id.values().any(|id| *id == actor) {
            self.insert_player_actor_id(synthetic_player_id(actor), actor);
        }
    }

    fn clear_actor_mappings(&mut self, actor_id: boxcars::ActorId) {
        for links in [
            &mut self.player_to_car,
            &mut self.player_to_team,
            &mut self.car_to_player,
            &mut self.car_to_boost,
            &mut self.car_to_jump,
            &mut self.car_to_double_jump,
            &mut self.car_to_dodge,
            &mut self.camera_settings_actor_to_player_actor,
            &mut self.player_actor_to_camera_settings_actor,
        ] {
            links.retain(|key, value| *key != actor_id && *value != actor_id);
        }
        self.player_to_actor_id
            .retain(|_, value| *value != actor_id);
        self.player_actor_to_loadout.remove(&actor_id);
        self.player_actor_to_camera_settings.remove(&actor_id);
        self.camera_settings_actor_to_settings.remove(&actor_id);
    }

    /// Refreshes the cached ball actor id, clearing it if the current ball was deleted.
    pub(crate) fn update_ball_id(&mut self, frame: &boxcars::Frame) -> SubtrActorResult<()> {
        // XXX: This assumes there is only ever one ball, which is safe (I think?)
        if self
            .ball_actor_id
            .is_some_and(|actor_id| frame.deleted_actors.contains(&actor_id))
        {
            self.ball_actor_id = None;
        }
        if self.ball_actor_id.is_none() {
            self.ball_actor_id = self.find_ball_actor();
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "mappings_tests.rs"]
mod tests;
