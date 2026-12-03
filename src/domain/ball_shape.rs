//! The collision shape of the ball in play.
//!
//! Soccar and most variants use the standard ball, but Hoops, Dropshot and
//! Snow Day each have their own: two larger spheres and a flat puck. Stats
//! that reason about the ball touching a car or resting on the floor read its
//! size from [`BallShape`].

use crate::{ReplayGameMode, ReplayMeta, STANDARD_BALL_RADIUS};

/// How far past its collision surface the ball's center is measured in
/// replays when it touches a car or rests on the floor.
const BALL_CONTACT_CLEARANCE: f32 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BallShape {
    /// Horizontal collision radius.
    pub radius: f32,
    /// Distance from the center to the bottom of the ball when it lies flat:
    /// the radius of a sphere, half the height of the puck.
    pub half_height: f32,
}

impl Default for BallShape {
    fn default() -> Self {
        Self::STANDARD
    }
}

impl BallShape {
    pub const STANDARD: Self = Self::sphere(STANDARD_BALL_RADIUS);
    pub const HOOPS: Self = Self::sphere(96.3831);
    pub const DROPSHOT: Self = Self::sphere(100.2565);
    pub const PUCK: Self = Self {
        radius: 114.25,
        half_height: 31.25,
    };

    pub const fn sphere(radius: f32) -> Self {
        Self {
            radius,
            half_height: radius,
        }
    }

    pub fn is_sphere(&self) -> bool {
        self.radius == self.half_height
    }

    /// The ball of a replay, by the archetype of the ball in play or, failing
    /// that, by the game mode.
    pub fn from_replay_meta(meta: &ReplayMeta) -> Self {
        meta.game_type
            .ball_archetype
            .as_deref()
            .and_then(Self::for_ball_archetype)
            .unwrap_or_else(|| Self::for_game_mode(meta.game_type.game_mode))
    }

    /// The shape of a ball archetype such as `Ball_Puck`, when it is not the
    /// standard ball.
    pub fn for_ball_archetype(ball_archetype: &str) -> Option<Self> {
        let normalized = ball_archetype.to_ascii_lowercase();
        if normalized.starts_with("ball_basketball") {
            Some(Self::HOOPS)
        } else {
            match normalized.as_str() {
                "ball_breakout" => Some(Self::DROPSHOT),
                "ball_puck" => Some(Self::PUCK),
                _ => None,
            }
        }
    }

    pub fn for_game_mode(game_mode: ReplayGameMode) -> Self {
        match game_mode {
            ReplayGameMode::Hoops => Self::HOOPS,
            ReplayGameMode::Dropshot => Self::DROPSHOT,
            ReplayGameMode::SnowDay => Self::PUCK,
            _ => Self::STANDARD,
        }
    }

    /// Distance from a car's hitbox to the ball's center at which they touch,
    /// for a sphere.
    pub fn contact_radius(&self) -> f32 {
        self.radius + BALL_CONTACT_CLEARANCE
    }

    /// Height of the ball's center above the floor it rests on.
    pub fn resting_height(&self) -> f32 {
        self.half_height + BALL_CONTACT_CLEARANCE
    }

    /// Gap between the ball's surface and a car's hitbox, from the offset of
    /// the ball's center to the nearest point of the hitbox in the hitbox's
    /// frame. The puck is taken to lie flat on the hitbox's floor plane.
    pub fn surface_gap(&self, center_offset: glam::Vec3) -> f32 {
        if self.is_sphere() {
            return center_offset.length() - self.contact_radius();
        }
        let horizontal = center_offset.truncate().length() - self.contact_radius();
        let vertical = center_offset.z.abs() - self.resting_height();
        if horizontal > 0.0 && vertical > 0.0 {
            horizontal.hypot(vertical)
        } else {
            horizontal.max(vertical)
        }
    }
}

#[cfg(test)]
#[path = "ball_shape_tests.rs"]
mod tests;
