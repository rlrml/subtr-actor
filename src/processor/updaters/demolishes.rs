use super::*;

const DEMOLISH_VELOCITY_NORMALIZATION_FACTOR: f32 = 100.0;

impl<'a> ReplayProcessor<'a> {
    /// Detects and records demolishes observed in actor state and frame updates.
    pub(crate) fn update_demolishes(
        &mut self,
        frame: &boxcars::Frame,
        frame_index: usize,
    ) -> SubtrActorResult<()> {
        self.current_frame_demolishes.clear();
        if self.demolish_format.is_none() {
            self.demolish_format = self.detect_demolish_format();
        }

        let new_demolishes: Vec<_> = self
            .get_active_demos()?
            .filter(|demo| !self.demolish_victim_respawned(demo))
            .collect();

        for demolish in new_demolishes {
            self.try_push_demolish(&demolish, frame, frame_index);
        }

        for update in &frame.updated_actors {
            let demolish = match &update.attribute {
                boxcars::Attribute::DemolishExtended(d) => {
                    self.demolish_format = Some(DemolishFormat::Extended);
                    Some(DemolishAttribute::Extended(**d))
                }
                boxcars::Attribute::DemolishFx(d) => {
                    self.demolish_format = Some(DemolishFormat::Fx);
                    Some(DemolishAttribute::Fx(**d))
                }
                _ => None,
            };
            if let Some(demolish) = demolish {
                self.try_push_demolish(&demolish, frame, frame_index);
            }
        }

        Ok(())
    }

    fn try_push_demolish(
        &mut self,
        demolish: &DemolishAttribute,
        frame: &boxcars::Frame,
        frame_index: usize,
    ) {
        self.failed_demolishes.retain(|failed| {
            failed.first_frame.abs_diff(frame_index) < MAX_DEMOLISH_KNOWN_FRAMES_PASSED
        });
        if self.demolish_is_known(demolish, frame_index) {
            self.failed_demolishes
                .retain(|failed| &failed.attribute != demolish);
            return;
        }
        if self
            .failed_demolishes
            .iter()
            .any(|failed| &failed.attribute == demolish && failed.waiting_for_players)
            && (self
                .get_player_id_from_car_id(&demolish.attacker_actor_id())
                .is_err()
                || self
                    .get_player_id_from_car_id(&demolish.victim_actor_id())
                    .is_err())
        {
            return;
        }
        match self.build_demolish_info(demolish, frame, frame_index) {
            Ok(info) => {
                self.failed_demolishes
                    .retain(|failed| &failed.attribute != demolish);
                self.current_frame_demolishes.push(info.clone());
                self.demolishes.push(info);
            }
            Err(error) => {
                // Retry as actor state arrives, but warn only once per window.
                if !self
                    .failed_demolishes
                    .iter()
                    .any(|failed| &failed.attribute == demolish)
                {
                    self.failed_demolishes.push(FailedDemolish {
                        attribute: demolish.clone(),
                        first_frame: frame_index,
                        waiting_for_players: matches!(
                            error.variant,
                            SubtrActorErrorVariant::NoMatchingPlayerId { .. }
                        ),
                    });
                    log::warn!(
                        "Error building demolish info: attacker_car={:?}, victim_car={:?}",
                        demolish.attacker_actor_id(),
                        demolish.victim_actor_id(),
                    );
                }
            }
        }
    }

    fn demolish_is_known(&self, demo: &DemolishAttribute, frame_index: usize) -> bool {
        let (Ok(attacker), Ok(victim)) = (
            self.get_player_id_from_car_id(&demo.attacker_actor_id()),
            self.get_player_id_from_car_id(&demo.victim_actor_id()),
        ) else {
            return false;
        };
        let attacker_velocity = self.normalize_vector_by_factor(
            demo.attacker_velocity(),
            DEMOLISH_VELOCITY_NORMALIZATION_FACTOR,
        );
        let victim_velocity = self.normalize_vector_by_factor(
            demo.victim_velocity(),
            DEMOLISH_VELOCITY_NORMALIZATION_FACTOR,
        );
        self.demolishes.iter().any(|existing| {
            existing.attacker == attacker
                && existing.victim == victim
                && existing.attacker_velocity == attacker_velocity
                && existing.victim_velocity == victim_velocity
                && existing.frame.abs_diff(frame_index) < MAX_DEMOLISH_KNOWN_FRAMES_PASSED
        })
    }

    fn build_demolish_info(
        &self,
        demo: &DemolishAttribute,
        frame: &boxcars::Frame,
        frame_index: usize,
    ) -> SubtrActorResult<DemolishInfo> {
        let attacker = self.get_player_id_from_car_id(&demo.attacker_actor_id())?;
        let victim = self.get_player_id_from_car_id(&demo.victim_actor_id())?;
        let attacker_location = self.get_normalized_player_position(&attacker);
        let (current_rigid_body, _) =
            self.get_player_rigid_body_and_updated_or_recently_deleted(&victim)?;
        Ok(DemolishInfo {
            time: frame.time,
            seconds_remaining: self.get_seconds_remaining()?,
            frame: frame_index,
            attacker,
            victim,
            attacker_velocity: self.normalize_vector_by_factor(
                demo.attacker_velocity(),
                DEMOLISH_VELOCITY_NORMALIZATION_FACTOR,
            ),
            victim_velocity: self.normalize_vector_by_factor(
                demo.victim_velocity(),
                DEMOLISH_VELOCITY_NORMALIZATION_FACTOR,
            ),
            attacker_location,
            victim_location: self.normalize_vector(current_rigid_body.location),
        })
    }
}

#[cfg(test)]
#[path = "demolishes_tests.rs"]
mod tests;
