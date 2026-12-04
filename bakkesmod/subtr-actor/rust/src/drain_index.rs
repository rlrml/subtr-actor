use super::*;

/// Streams whose events the HUD drains. The live engine projects only the
/// nodes owning these on its interim cadence; everything else is projected
/// on demand.
pub(crate) const LIVE_DRAINED_STREAMS: &[&str] = &[
    "air_dribble",
    "backboard",
    "ball_carry",
    "boost_pickups",
    "bump",
    "ceiling_shot",
    "center",
    "demolition",
    "dodge_reset",
    "double_tap",
    "fifty_fifty",
    "flick",
    "flip_reset",
    "goal_context",
    "half_flip",
    "half_volley",
    "one_timer",
    "pass",
    "pinch",
    "rush",
    "speed_flip",
    "timeline",
    "wall_aerial",
    "wall_aerial_shot",
    "wavedash",
    "whiff",
];

/// Incremental equivalent of running `push_drainable_events_from_timeline`
/// over the whole event view after every projection: drain ids are the
/// events' own ids, so only the events the log's new transactions upserted
/// need offering, and offering an emitted id again is a no-op.
#[derive(Default)]
pub(crate) struct DrainIndex {
    transactions_seen: usize,
}

pub(crate) struct DrainQueues<'a> {
    pub(crate) mechanics: MechanicSink<'a>,
    pub(crate) team_events: &'a mut Vec<SaTeamEvent>,
    pub(crate) emitted_team_event_ids: &'a mut HashSet<String>,
    pub(crate) goal_context_events: &'a mut Vec<SaGoalContextEvent>,
    pub(crate) emitted_goal_context_ids: &'a mut HashSet<String>,
}

impl DrainQueues<'_> {
    /// Orders the queues after a batch was pushed. The annotations pushed by
    /// this batch, from `first_annotation` on, are ordered among themselves
    /// only, so earlier undrained annotations keep their place.
    pub(crate) fn finish_batch(&mut self, first_annotation: usize) {
        let annotations = &mut *self.mechanics.annotations;
        if annotations.len() > first_annotation {
            pair_flip_reset_uses(annotations);
            sort_annotations(&mut annotations[first_annotation..]);
        }
        self.mechanics.events.sort_by(|left, right| {
            left.time
                .total_cmp(&right.time)
                .then_with(|| left.frame_number.cmp(&right.frame_number))
                .then_with(|| (left.kind as u32).cmp(&(right.kind as u32)))
                .then_with(|| left.player_index.cmp(&right.player_index))
        });
        self.team_events.sort_by(|left, right| {
            left.end_time
                .total_cmp(&right.end_time)
                .then_with(|| left.end_frame.cmp(&right.end_frame))
                .then_with(|| (left.kind as u32).cmp(&(right.kind as u32)))
                .then_with(|| left.is_team_0.cmp(&right.is_team_0))
        });
        self.goal_context_events.sort_by(|left, right| {
            left.time
                .total_cmp(&right.time)
                .then_with(|| left.frame_number.cmp(&right.frame_number))
                .then_with(|| {
                    left.scoring_team_is_team_0
                        .cmp(&right.scoring_team_is_team_0)
                })
        });
    }
}

impl DrainIndex {
    /// Pushes the drainable events made new by the log's transactions since
    /// the previous call.
    pub(crate) fn push_new_events(
        &mut self,
        log: &TimelineTransactionLog,
        queues: DrainQueues<'_>,
    ) {
        let mut seen = HashSet::new();
        let changed: Vec<&Event> = log
            .transactions_since(self.transactions_seen)
            .iter()
            .filter_map(|transaction| match transaction {
                EventTransaction::Upsert { event, .. } => Some(event.meta.id.as_str()),
                EventTransaction::Retract { .. } => None,
            })
            .filter(|id| seen.insert(*id))
            .filter_map(|id| log.current_event(id))
            .collect();
        self.transactions_seen = log.transaction_count();
        push_drainable_events(queues, &changed);
    }
}
