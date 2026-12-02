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
    "rush",
    "speed_flip",
    "timeline",
    "wall_aerial",
    "wall_aerial_shot",
    "wavedash",
    "whiff",
];

/// The groups `push_drainable_events_from_timeline` filters the event view
/// into, in the order it pushes them.
#[derive(Clone, Copy)]
enum DrainCategory {
    Mechanic,
    Backboard,
    Whiff,
    BoostPickup,
    Bump,
    Demolition,
    Timeline,
    FiftyFifty,
    GoalContext,
    Rush,
}

const DRAIN_CATEGORIES: [DrainCategory; 10] = [
    DrainCategory::Mechanic,
    DrainCategory::Backboard,
    DrainCategory::Whiff,
    DrainCategory::BoostPickup,
    DrainCategory::Bump,
    DrainCategory::Demolition,
    DrainCategory::Timeline,
    DrainCategory::FiftyFifty,
    DrainCategory::GoalContext,
    DrainCategory::Rush,
];

fn category_mask(event: &Event) -> u16 {
    let mut mask = 0;
    if event_mechanic_kind(event).is_some() {
        mask |= 1 << DrainCategory::Mechanic as u16;
    }
    let category = match &event.payload {
        EventPayload::Backboard(_) => Some(DrainCategory::Backboard),
        EventPayload::Whiff(_) => Some(DrainCategory::Whiff),
        EventPayload::BoostPickup(_) => Some(DrainCategory::BoostPickup),
        EventPayload::Bump(_) => Some(DrainCategory::Bump),
        EventPayload::Demolition(_) => Some(DrainCategory::Demolition),
        EventPayload::Timeline(_) => Some(DrainCategory::Timeline),
        EventPayload::FiftyFifty(_) => Some(DrainCategory::FiftyFifty),
        EventPayload::GoalContext(_) => Some(DrainCategory::GoalContext),
        EventPayload::Rush(_) => Some(DrainCategory::Rush),
        _ => None,
    };
    if let Some(category) = category {
        mask |= 1 << category as u16;
    }
    mask
}

/// `TimelineTransactionLog::current_events` order.
#[derive(Clone, Debug, PartialEq)]
struct ViewKey {
    start_time: f32,
    stream: String,
    id: String,
}

impl ViewKey {
    fn of(event: &Event) -> Self {
        Self {
            start_time: event.meta.timing.start().1,
            stream: event.meta.stream.clone(),
            id: event.meta.id.clone(),
        }
    }
}

impl Eq for ViewKey {}

impl PartialOrd for ViewKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ViewKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.start_time
            .total_cmp(&other.start_time)
            .then_with(|| self.stream.cmp(&other.stream))
            .then_with(|| self.id.cmp(&other.id))
    }
}

type SpanKey = (u32, u32, u64);
type SpanEnd = (u64, f32);

struct Member {
    key: ViewKey,
    mask: u16,
    span: Option<SpanKey>,
}

/// Incremental equivalent of running `push_drainable_events_from_timeline`
/// over the whole event view after every projection.
///
/// Several drain ids embed an event's position among the events of its kind,
/// so each kind keeps its slice of the view in view order. After a projection
/// only the suffix starting at the first changed position is pushed again;
/// everything before it was already offered with the same id, and offering an
/// emitted id again is a no-op.
#[derive(Default)]
pub(crate) struct DrainIndex {
    transactions_seen: usize,
    members: HashMap<String, Member>,
    categories: [Vec<ViewKey>; DRAIN_CATEGORIES.len()],
    span_ends: HashMap<SpanKey, Vec<(ViewKey, SpanEnd)>>,
}

pub(crate) struct DrainQueues<'a> {
    pub(crate) events: &'a mut Vec<SaMechanicEvent>,
    pub(crate) emitted_mechanic_ids: &'a mut HashSet<String>,
    pub(crate) team_events: &'a mut Vec<SaTeamEvent>,
    pub(crate) emitted_team_event_ids: &'a mut HashSet<String>,
    pub(crate) goal_context_events: &'a mut Vec<SaGoalContextEvent>,
    pub(crate) emitted_goal_context_ids: &'a mut HashSet<String>,
}

impl DrainIndex {
    /// Pushes the drainable events made new by the log's transactions since
    /// the previous call.
    pub(crate) fn push_new_events(
        &mut self,
        log: &TimelineTransactionLog,
        mut queues: DrainQueues<'_>,
    ) {
        let mut first_changed = [None; DRAIN_CATEGORIES.len()];
        for transaction in log.transactions_since(self.transactions_seen) {
            self.remove(transaction.event_id(), &mut first_changed);
            if let EventTransaction::Upsert { event, .. } = transaction {
                self.insert(event, &mut first_changed);
            }
        }
        self.transactions_seen = log.transaction_count();

        let mechanic_count = queues.events.len();
        let team_event_count = queues.team_events.len();
        let goal_context_count = queues.goal_context_events.len();
        for category in DRAIN_CATEGORIES {
            let Some(first) = first_changed[category as usize] else {
                continue;
            };
            // Timeline and goal-context ids count occurrences across the whole
            // kind, so those (short) lists are always pushed in full.
            let first = match category {
                DrainCategory::Timeline | DrainCategory::GoalContext => 0,
                _ => first,
            };
            let events = self.categories[category as usize][first..]
                .iter()
                .filter_map(|key| log.current_event(&key.id));
            push_category(category, first, events, &mut queues);
        }

        if queues.events.len() != mechanic_count {
            queues.events.sort_by(|left, right| {
                left.time
                    .total_cmp(&right.time)
                    .then_with(|| left.frame_number.cmp(&right.frame_number))
                    .then_with(|| (left.kind as u32).cmp(&(right.kind as u32)))
                    .then_with(|| left.player_index.cmp(&right.player_index))
            });
        }
        if queues.team_events.len() != team_event_count {
            queues.team_events.sort_by(|left, right| {
                left.end_time
                    .total_cmp(&right.end_time)
                    .then_with(|| left.end_frame.cmp(&right.end_frame))
                    .then_with(|| (left.kind as u32).cmp(&(right.kind as u32)))
                    .then_with(|| left.is_team_0.cmp(&right.is_team_0))
            });
        }
        if queues.goal_context_events.len() != goal_context_count {
            queues.goal_context_events.sort_by(|left, right| {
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

    /// The extent of the latest-ordered mechanic span with this start, as the
    /// annotation drain pairs it with a drained mechanic event.
    pub(crate) fn span_end(
        &self,
        kind: SaMechanicKind,
        player: u32,
        start_frame: u64,
    ) -> Option<SpanEnd> {
        self.span_ends
            .get(&(kind as u32, player, start_frame))?
            .iter()
            .max_by(|left, right| left.0.cmp(&right.0))
            .map(|(_, end)| *end)
    }

    fn remove(&mut self, id: &str, first_changed: &mut [Option<usize>]) {
        let Some(member) = self.members.remove(id) else {
            return;
        };
        for category in DRAIN_CATEGORIES {
            if member.mask & (1 << category as u16) == 0 {
                continue;
            }
            let list = &mut self.categories[category as usize];
            if let Ok(position) = list.binary_search(&member.key) {
                list.remove(position);
                note_change(&mut first_changed[category as usize], position);
            }
        }
        if let Some(span) = member.span
            && let Some(ends) = self.span_ends.get_mut(&span)
        {
            ends.retain(|(key, _)| key.id != member.key.id);
            if ends.is_empty() {
                self.span_ends.remove(&span);
            }
        }
    }

    fn insert(&mut self, event: &Event, first_changed: &mut [Option<usize>]) {
        let mask = category_mask(event);
        let span = mechanic_span(event);
        if mask == 0 && span.is_none() {
            return;
        }
        let key = ViewKey::of(event);
        for category in DRAIN_CATEGORIES {
            if mask & (1 << category as u16) == 0 {
                continue;
            }
            let list = &mut self.categories[category as usize];
            let position = list.binary_search(&key).unwrap_or_else(|position| position);
            list.insert(position, key.clone());
            note_change(&mut first_changed[category as usize], position);
        }
        if let Some((span_key, end)) = span {
            self.span_ends
                .entry(span_key)
                .or_default()
                .push((key.clone(), end));
        }
        self.members.insert(
            event.meta.id.clone(),
            Member {
                key,
                mask,
                span: span.map(|(span_key, _)| span_key),
            },
        );
    }
}

fn note_change(first_changed: &mut Option<usize>, position: usize) {
    *first_changed = Some(first_changed.map_or(position, |first| first.min(position)));
}

fn mechanic_span(event: &Event) -> Option<(SpanKey, SpanEnd)> {
    let EventTiming::Span {
        start_frame,
        end_frame,
        end_time,
        ..
    } = event.meta.timing
    else {
        return None;
    };
    let kind = event_mechanic_kind(event)?;
    let player = player_index(event.meta.primary_player.as_ref()?);
    Some((
        (kind as u32, player, start_frame as u64),
        (end_frame as u64, end_time),
    ))
}

fn push_category<'a>(
    category: DrainCategory,
    first_index: usize,
    events: impl Iterator<Item = &'a Event>,
    queues: &mut DrainQueues<'_>,
) {
    let pending = &mut *queues.events;
    let emitted = &mut *queues.emitted_mechanic_ids;
    match category {
        DrainCategory::Mechanic => push_mechanic_events_from_timeline(pending, emitted, events),
        DrainCategory::Backboard => push_backboard_events_from_timeline(
            pending,
            emitted,
            first_index,
            events.filter_map(|event| match &event.payload {
                EventPayload::Backboard(payload) => Some(payload),
                _ => None,
            }),
        ),
        DrainCategory::Whiff => push_whiff_events_from_timeline(
            pending,
            emitted,
            first_index,
            events.filter_map(|event| match &event.payload {
                EventPayload::Whiff(payload) => Some(payload),
                _ => None,
            }),
        ),
        DrainCategory::BoostPickup => push_boost_pickup_events_from_timeline(
            pending,
            emitted,
            first_index,
            events.filter_map(|event| match &event.payload {
                EventPayload::BoostPickup(payload) => Some(payload),
                _ => None,
            }),
        ),
        DrainCategory::Bump => push_bump_events_from_timeline(
            pending,
            emitted,
            first_index,
            events.filter_map(|event| match &event.payload {
                EventPayload::Bump(payload) => Some(payload),
                _ => None,
            }),
        ),
        DrainCategory::Demolition => push_demolition_events_from_timeline(
            pending,
            emitted,
            first_index,
            events.filter_map(|event| match &event.payload {
                EventPayload::Demolition(payload) => Some(payload),
                _ => None,
            }),
        ),
        DrainCategory::Timeline => push_timeline_events_from_timeline(
            pending,
            emitted,
            events.filter_map(|event| match &event.payload {
                EventPayload::Timeline(payload) => Some(payload),
                _ => None,
            }),
        ),
        DrainCategory::FiftyFifty => push_fifty_fifty_events_from_timeline(
            pending,
            emitted,
            first_index,
            events.filter_map(|event| match &event.payload {
                EventPayload::FiftyFifty(payload) => Some(payload),
                _ => None,
            }),
        ),
        DrainCategory::GoalContext => {
            let goal_contexts: Vec<_> = events
                .filter_map(|event| match &event.payload {
                    EventPayload::GoalContext(payload) => Some(payload),
                    _ => None,
                })
                .collect();
            push_goal_tag_events_from_timeline(pending, emitted, goal_contexts.iter().copied());
            push_goal_context_events_from_timeline(
                queues.goal_context_events,
                queues.emitted_goal_context_ids,
                goal_contexts,
            );
        }
        DrainCategory::Rush => push_rush_events_from_timeline(
            queues.team_events,
            queues.emitted_team_event_ids,
            events.filter_map(|event| match &event.payload {
                EventPayload::Rush(payload) => Some(payload),
                _ => None,
            }),
        ),
    }
}
