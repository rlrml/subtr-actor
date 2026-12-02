use super::*;

/// Car-to-ball centre distance within which a ball impulse is credited to a
/// car.
pub(crate) const CAR_BALL_CONTACT_MAX_DISTANCE: f32 = 300.0;

/// Ball and car state on one sampled frame.
#[derive(Debug, Clone)]
pub(crate) struct BallContactSample {
    pub(crate) time: f32,
    pub(crate) ball_position: glam::Vec3,
    pub(crate) ball_velocity: glam::Vec3,
    players: Vec<(PlayerId, Option<glam::Vec3>, Option<f32>)>,
}

impl BallContactSample {
    pub(crate) fn player_position(&self, player: &PlayerId) -> Option<glam::Vec3> {
        self.player(player).and_then(|(position, _)| position)
    }

    pub(crate) fn player_speed(&self, player: &PlayerId) -> Option<f32> {
        self.player(player).and_then(|(_, speed)| speed)
    }

    fn player(&self, player: &PlayerId) -> Option<(Option<glam::Vec3>, Option<f32>)> {
        self.players
            .iter()
            .find(|(id, _, _)| id == player)
            .map(|(_, position, speed)| (*position, *speed))
    }

    fn player_near_ball(&self, player: &PlayerId) -> Option<bool> {
        let position = self.player_position(player)?;
        Some(position.distance(self.ball_position) <= CAR_BALL_CONTACT_MAX_DISTANCE)
    }
}

/// A short rolling history of ball and car samples, for measuring what a
/// car's contact did to the ball around a touch whose reported frame can be
/// off from the physical impulse.
#[derive(Debug, Clone, Default)]
pub(crate) struct BallContactHistory {
    samples: VecDeque<BallContactSample>,
}

impl BallContactHistory {
    /// Appends the frame's sample and drops samples older than `retention`
    /// seconds, keeping one older sample as the first step's anchor.
    pub(crate) fn record(
        &mut self,
        frame: &FrameInfo,
        ball: &BallFrameState,
        players: &PlayerFrameState,
        retention: f32,
    ) {
        let Some(ball) = ball.sample() else {
            return;
        };
        let cutoff = frame.time - retention;
        while self.samples.len() > 1 && self.samples[1].time <= cutoff {
            self.samples.pop_front();
        }
        self.samples.push_back(BallContactSample {
            time: frame.time,
            ball_position: ball.position(),
            ball_velocity: ball.velocity(),
            players: players
                .players
                .iter()
                .map(|player| (player.player_id.clone(), player.position(), player.speed()))
                .collect(),
        });
    }

    pub(crate) fn samples(&self) -> impl Iterator<Item = &BallContactSample> {
        self.samples.iter()
    }

    /// Consecutive sample pairs.
    pub(crate) fn steps(&self) -> impl Iterator<Item = (&BallContactSample, &BallContactSample)> {
        self.samples.iter().zip(self.samples.iter().skip(1))
    }

    pub(crate) fn latest_step(&self) -> Option<(&BallContactSample, &BallContactSample)> {
        let len = self.samples.len();
        (len >= 2).then(|| (&self.samples[len - 2], &self.samples[len - 1]))
    }

    /// Gravity-compensated ball velocity change over a step, if `player`'s car
    /// was close enough to the ball to cause it: `None` when the car has no
    /// position in either sample, zero when it was too far away.
    pub(crate) fn attributed_step_impulse(
        previous: &BallContactSample,
        current: &BallContactSample,
        player: &PlayerId,
    ) -> Option<f32> {
        let near = [previous, current]
            .into_iter()
            .filter_map(|sample| sample.player_near_ball(player))
            .collect::<Vec<_>>();
        if near.is_empty() {
            return None;
        }
        if !near.contains(&true) {
            return Some(0.0);
        }
        let elapsed = (current.time - previous.time).max(0.0);
        let expected_delta = glam::Vec3::new(0.0, 0.0, STANDARD_BALL_GRAVITY_Z * elapsed);
        Some((current.ball_velocity - previous.ball_velocity - expected_delta).length())
    }
}
