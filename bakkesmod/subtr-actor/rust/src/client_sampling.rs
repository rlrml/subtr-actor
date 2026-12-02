use super::*;
use subtr_actor::boost_pad_locations::standard_soccar_boost_pad_layout;

#[derive(Default)]
pub(crate) struct ClientSample {
    scores: Option<(i32, i32)>,
    stats: HashMap<u32, LiveMatchStats>,
    local_boost: Option<(u32, f32, glam::Vec3)>,
    pickup_sequence: u8,
}

impl ClientSample {
    /// Returns the baseline to commit only after the graph accepts the frame.
    pub(crate) fn derive(&self, frame: &mut LiveFrame, local_index: u32) -> Self {
        let mut next = Self {
            scores: frame.team_zero_score.zip(frame.team_one_score),
            pickup_sequence: self.pickup_sequence,
            ..Self::default()
        };
        let scoring_team = self.scores.zip(next.scores).and_then(|((a, b), (c, d))| {
            match (c.checked_sub(a), d.checked_sub(b)) {
                (Some(1), Some(0)) => Some(true),
                (Some(0), Some(1)) => Some(false),
                _ => None,
            }
        });
        let mut scorers = Vec::new();
        for player in &mut frame.players {
            let id = player.canonical_player_id();
            if let Some(stats) = player.match_stats {
                next.stats.insert(player.player_index, stats);
                if let Some(prev) = self.stats.get(&player.player_index) {
                    if scoring_team == Some(player.is_team_0)
                        && stats.goals.checked_sub(prev.goals) == Some(1)
                    {
                        scorers.push(id.clone());
                    }
                    for (a, b, kind) in [
                        (prev.shots, stats.shots, LivePlayerStatEventKind::Shot),
                        (prev.saves, stats.saves, LivePlayerStatEventKind::Save),
                        (prev.assists, stats.assists, LivePlayerStatEventKind::Assist),
                    ] {
                        if b.checked_sub(a) == Some(1) {
                            let shot = kind == LivePlayerStatEventKind::Shot;
                            frame.events.player_stat_events.push(LivePlayerStatEvent {
                                timing: LiveEventTiming::default(),
                                player: id.clone(),
                                is_team_0: player.is_team_0,
                                kind,
                                shot_ball: frame.ball.filter(|_| shot),
                                shot_player: player.rigid_body.filter(|_| shot),
                            });
                        }
                    }
                }
            }
            if player.player_index != local_index {
                player.jump_active = 0;
                player.double_jump_active = 0;
                player.dodge_active = 0;
                player.boost_active = 0;
                player.boost_amount = -1.0;
                player.last_boost_amount = -1.0;
                continue;
            }
            if let Some(body) = player.rigid_body.filter(|_| player.boost_amount >= 0.0) {
                let loc = body.location;
                let pos = glam::vec3(loc.x, loc.y, loc.z);
                next.local_boost = Some((local_index, player.boost_amount, pos));
                if let Some((prev_id, amount, prev_pos)) = self.local_boost
                    && prev_id == local_index
                    && player.boost_amount > amount
                    && frame.dt > 0.0
                    && frame.dt < 0.15
                    && pos.distance(prev_pos) <= 2500.0 * frame.dt + 50.0
                    && frame.ball_has_been_hit != Some(false)
                    && frame.game_state != Some(subtr_actor::GAME_STATE_GOAL_SCORED_REPLAY)
                    && let Some(index) = standard_soccar_boost_pad_layout()
                        .iter()
                        .position(|(pad, _)| pos.distance(*pad) <= 230.0)
                {
                    next.pickup_sequence = next.pickup_sequence.wrapping_add(1);
                    frame.events.boost_pad_events.push(LiveBoostPadEvent {
                        timing: LiveEventTiming::default(),
                        pad_id: (index + 1).to_string(),
                        kind: LiveBoostPadEventKind::PickedUp,
                        sequence: next.pickup_sequence,
                        player: Some(id),
                    });
                }
            }
        }
        if let Some(scoring_team_is_team_0) = scoring_team {
            frame.events.goals.push(LiveGoalEvent {
                timing: LiveEventTiming::default(),
                scoring_team_is_team_0,
                player: (scorers.len() == 1).then(|| scorers.remove(0)),
                team_zero_score: frame.team_zero_score,
                team_one_score: frame.team_one_score,
            });
        }
        next
    }
}

#[cfg(test)]
#[path = "client_sampling_tests.rs"]
mod tests;
