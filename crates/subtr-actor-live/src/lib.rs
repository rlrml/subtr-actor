//! Shared live-frame model for subtr-actor integrations.
//!
//! Live samplers (the BakkesMod plugin today, a WebSocket exporter next)
//! convert host game state into the owned [`LiveFrame`] model. This crate then
//! derives per-frame graph events with [`LiveEventGenerator`] and exposes the
//! frame through [`LiveProcessorView`] so the same analysis pipeline that
//! processes replays can run on live data.

#![allow(clippy::result_large_err)]

mod drain;
mod generator;
mod meta;
mod model;
mod protocol;
#[cfg(feature = "server")]
pub mod server;
mod view;
mod wire;

pub use drain::*;
pub use generator::*;
pub use meta::*;
pub use model::*;
pub use protocol::*;
#[cfg(feature = "server")]
pub use server::*;
pub use view::*;
pub use wire::*;

use subtr_actor::{FrameEventsState, FrameInput, LivePlayState, ReplayMeta};

/// Builds the analysis-graph [`FrameInput`] for one live frame.
///
/// Also returns the derived per-frame events and live-play state so callers
/// (e.g. a live export server) can forward them alongside the frame.
pub fn frame_input_from_live_frame(
    generator: &mut LiveEventGenerator,
    history: &mut LiveEventHistory,
    replay_meta: Option<&ReplayMeta>,
    frame: LiveFrame,
) -> (FrameInput, FrameEventsState, LivePlayState) {
    frame_input_from_live_frame_with_off_ball_refreshes(generator, history, replay_meta, frame, &[])
}

/// Like [`frame_input_from_live_frame`], for a sampler that reports which of
/// `frame.events.dodge_refreshes` came from wheels resting on something other
/// than the ball, such as another car. Those are recorded as dodge resets that
/// are never flip resets.
pub fn frame_input_from_live_frame_with_off_ball_refreshes(
    generator: &mut LiveEventGenerator,
    history: &mut LiveEventHistory,
    replay_meta: Option<&ReplayMeta>,
    frame: LiveFrame,
    off_ball_refreshes: &[LiveDodgeRefreshedEvent],
) -> (FrameInput, FrameEventsState, LivePlayState) {
    let off_ball = explicit_dodge_refresh_keys(&frame_info(&frame), off_ball_refreshes);
    let (frame_events, live_play) =
        generator.frame_events_with_off_ball_refreshes(&frame, &off_ball);
    history.append_frame_events(&frame_events);
    let frame_number = frame.frame_number as usize;
    let time = frame.time;
    let dt = frame.dt;
    let view = LiveProcessorView::new(replay_meta, frame, frame_events.clone(), history);
    let mut frame_input =
        FrameInput::timeline_with_live_play_state(&view, frame_number, time, dt, live_play.clone());
    frame_input.mark_off_ball_dodge_refreshes(off_ball);
    (frame_input, frame_events, live_play)
}
