use super::*;

const MAX_EVENT_AFTER_GOAL_SECONDS: f32 = 0.05;
const GOAL_KICKOFF_BOUNDARY_EPSILON_SECONDS: f32 = 0.05;
const SCORING_TOUCH_MATCH_EPSILON_SECONDS: f32 = 0.05;

pub(super) fn tag_goals_by_height(
    goals: &[GoalContextEvent],
    kind: GoalTagKind,
    min_ball_z: f32,
) -> Vec<GoalTagAssignment> {
    let mut tags = Vec::new();
    for (goal_index, goal) in goals.iter().enumerate() {
        let Some(touch) = goal.scorer_last_touch.as_ref() else {
            continue;
        };
        let Some(ball_position) = touch.ball_position else {
            continue;
        };
        if ball_position.z < min_ball_z {
            continue;
        }
        tags.push(goal_tag(
            GoalTaggingContext { goal_index },
            kind,
            1.0,
            vec![last_touch_evidence(touch)],
        ));
    }
    tags
}

pub(super) fn tag_goals_by_possession_touch_height<'a>(
    goals: &[GoalContextEvent],
    touch_events: &[TouchClassificationEvent],
    possession_events: impl DoubleEndedIterator<Item = &'a PossessionEvent> + Clone,
    kind: GoalTagKind,
    min_ball_z: f32,
) -> Vec<GoalTagAssignment> {
    let mut tags = Vec::new();
    for (goal_index, goal) in goals.iter().enumerate() {
        let possession_start_frame =
            scoring_possession_start_frame(goal, possession_events.clone());
        let Some((event_index, touch)) =
            highest_possession_touch(goal, touch_events, possession_start_frame, min_ball_z)
        else {
            continue;
        };
        tags.push(mechanic_goal_tag(
            GoalTaggingContext { goal_index },
            kind,
            1.0,
            mechanic_goal_performer(goal, &touch.player),
            mechanic_goal_modifiers(goal, &touch.player),
            mechanic_goal_evidence(goal, leadup_touch_evidence(touch)),
            vec![GoalTagEventRef {
                stream: GoalTagEventStream::Touch,
                index: event_index,
            }],
            Vec::new(),
        ));
    }
    tags
}

/// First frame of the scoring team's possession that led to the goal, anchored
/// at the scorer's final touch when available. Walking back stops at the
/// previous neutral/opponent possession, so the window never reaches across a
/// turnover, kickoff, or prior goal. If the scoring team has no possession span
/// at the scoring touch, fall back to that touch so stale earlier possessions
/// stay out of scope.
fn scoring_possession_start_frame<'a>(
    goal: &GoalContextEvent,
    possession_events: impl DoubleEndedIterator<Item = &'a PossessionEvent>,
) -> usize {
    let anchor_frame = goal
        .scorer_last_touch
        .as_ref()
        .map(|touch| touch.frame)
        .unwrap_or(goal.frame);
    let scoring_state = if goal.scoring_team_is_team_0 {
        "team_zero"
    } else {
        "team_one"
    };
    let is_scoring_possession = |event: &PossessionEvent| event.possession_state == scoring_state;

    let mut spans = possession_events.rev();
    let Some(anchor) = spans.find(|event| {
        is_scoring_possession(event)
            && event.frame <= anchor_frame
            && event.end_frame >= anchor_frame
    }) else {
        return anchor_frame;
    };
    spans
        .take_while(|event| is_scoring_possession(event))
        .last()
        .unwrap_or(anchor)
        .frame
}

/// The scoring-team touch within the goal's possession (and at or before the
/// goal) with the greatest ball height, provided that height meets `min_ball_z`.
/// Returns the touch's index in `touch_events` alongside the touch.
fn highest_possession_touch<'a>(
    goal: &GoalContextEvent,
    touch_events: &'a [TouchClassificationEvent],
    possession_start_frame: usize,
    min_ball_z: f32,
) -> Option<(usize, &'a TouchClassificationEvent)> {
    touch_events
        .iter()
        .enumerate()
        .filter(|(_, touch)| possession_touch_matches_goal(touch, goal, possession_start_frame))
        .filter_map(|(index, touch)| {
            touch
                .ball_position
                .filter(|ball_position| ball_position[2] >= min_ball_z)
                .map(|ball_position| (index, touch, ball_position[2]))
        })
        .max_by(|left, right| {
            left.2
                .total_cmp(&right.2)
                .then_with(|| left.1.frame.cmp(&right.1.frame))
        })
        .map(|(index, touch, _)| (index, touch))
}

fn possession_touch_matches_goal(
    touch: &TouchClassificationEvent,
    goal: &GoalContextEvent,
    possession_start_frame: usize,
) -> bool {
    touch.is_team_0 == goal.scoring_team_is_team_0
        && touch.frame >= possession_start_frame
        && touch.frame <= goal.frame
}

/// Tags goals whose scoring touch was the last touch on the ball by anyone,
/// from its ball position. A later touch by another player (a redirect, a
/// failed clear into the own net) makes that touch, not the scorer's, the one
/// the goal came from. Touches within the scoring-touch match tolerance count as
/// the same contact (a 50/50 sampled a frame apart).
pub(super) fn tag_goals_by_final_touch_attacking_y(
    goals: &[GoalContextEvent],
    touch_events: &[TouchClassificationEvent],
    kind: GoalTagKind,
    max_attacking_y: f32,
    max_touch_to_goal_seconds: f32,
) -> Vec<GoalTagAssignment> {
    let mut tags = Vec::new();
    for (goal_index, goal) in goals.iter().enumerate() {
        let Some(touch) = goal.scorer_last_touch.as_ref() else {
            continue;
        };
        if goal.time - touch.time > max_touch_to_goal_seconds {
            continue;
        }
        if touch_events.iter().any(|later| {
            later.frame > touch.frame
                && later.time - touch.time > SCORING_TOUCH_MATCH_EPSILON_SECONDS
                && later.time <= goal.time
        }) {
            continue;
        }
        let Some(ball_position) = touch.ball_position else {
            continue;
        };
        let attacking_y = normalized_y(goal.scoring_team_is_team_0, position_to_vec(ball_position));
        if attacking_y > max_attacking_y {
            continue;
        }
        tags.push(goal_tag(
            GoalTaggingContext { goal_index },
            kind,
            1.0,
            vec![last_touch_evidence(touch)],
        ));
    }
    tags
}

/// Tags point mechanics only while the mechanic remains part of the scoring
/// team's uninterrupted touch sequence through its final scoring touch. A
/// defending-team touch before that final touch breaks the causal chain even
/// when the mechanic still falls inside the calculator's wall-clock window.
/// A save attempt after the final scoring touch does not erase the mechanic
/// when the ball still crosses the goal line.
pub(super) fn tag_goals_by_point_mechanic_event<E: GoalMechanicPointEvent>(
    goals: &[GoalContextEvent],
    events: &[E],
    touch_events: &[TouchClassificationEvent],
    kind: GoalTagKind,
    max_event_to_goal_seconds: f32,
) -> Vec<GoalTagAssignment> {
    tag_goals_by_point_mechanic_event_matching(
        goals,
        events,
        kind,
        max_event_to_goal_seconds,
        |event, goal| {
            let final_scoring_touch = goal.scorer_last_touch.as_ref();
            let final_scoring_frame = final_scoring_touch.map_or(goal.frame, |touch| touch.frame);
            let final_scoring_time = final_scoring_touch.map_or(goal.time, |touch| touch.time);
            !touch_events.iter().any(|touch| {
                touch.is_team_0 != goal.scoring_team_is_team_0
                    && frame_time_is_after(
                        touch.frame,
                        touch.time,
                        event.event_frame(),
                        event.event_time(),
                    )
                    && !frame_time_is_after(
                        touch.frame,
                        touch.time,
                        final_scoring_frame,
                        final_scoring_time,
                    )
            })
        },
    )
}

fn tag_goals_by_point_mechanic_event_matching<E, F>(
    goals: &[GoalContextEvent],
    events: &[E],
    kind: GoalTagKind,
    max_event_to_goal_seconds: f32,
    additional_match: F,
) -> Vec<GoalTagAssignment>
where
    E: GoalMechanicPointEvent,
    F: Fn(&E, &GoalContextEvent) -> bool,
{
    let mut tags = Vec::new();
    for (goal_index, goal) in goals.iter().enumerate() {
        let ctx = GoalTaggingContext { goal_index };
        let Some((event_index, event)) = events
            .iter()
            .enumerate()
            .filter(|(_, event)| point_event_matches_goal(*event, goal))
            .filter(|(_, event)| goal.time - event.event_time() <= max_event_to_goal_seconds)
            .filter(|(_, event)| additional_match(*event, goal))
            .max_by(|left, right| {
                left.1
                    .event_time()
                    .total_cmp(&right.1.event_time())
                    .then_with(|| left.1.event_frame().cmp(&right.1.event_frame()))
            })
        else {
            continue;
        };

        tags.push(mechanic_goal_tag(
            ctx,
            kind,
            event.event_confidence(),
            mechanic_goal_performer(goal, event.event_player()),
            mechanic_goal_modifiers(goal, event.event_player()),
            mechanic_goal_evidence(goal, point_mechanic_evidence(event)),
            vec![event.event_ref(event_index)],
            event.goal_tag_details(),
        ));
    }
    tags
}

fn frame_time_is_after(frame: usize, time: f32, other_frame: usize, other_time: f32) -> bool {
    frame > other_frame || (frame == other_frame && time > other_time)
}

pub(super) fn latest_goal_tag_assignments(
    calculators: &[&[GoalTagAssignment]],
) -> Vec<GoalTagAssignment> {
    let mut assignments: Vec<GoalTagAssignment> = Vec::new();
    for assignment in calculators.iter().flat_map(|events| events.iter()) {
        if let Some(existing) = assignments
            .iter_mut()
            .find(|existing| existing.goal_index == assignment.goal_index)
        {
            if goal_tag_assignment_time(assignment) > goal_tag_assignment_time(existing) {
                *existing = assignment.clone();
            }
        } else {
            assignments.push(assignment.clone());
        }
    }
    assignments.sort_by_key(|assignment| assignment.goal_index);
    assignments
}

fn goal_tag_assignment_time(assignment: &GoalTagAssignment) -> f32 {
    assignment
        .tag
        .metadata()
        .evidence
        .first()
        .map(|evidence| evidence.time)
        .unwrap_or(0.0)
}

pub(super) fn point_event_matches_goal<E: GoalMechanicPointEvent>(
    event: &E,
    goal: &GoalContextEvent,
) -> bool {
    event.event_team_is_team_0() == goal.scoring_team_is_team_0
        && event_time_is_in_goal_play(event.event_time(), goal)
        && event.event_frame() <= goal.frame
}

pub(super) fn scoring_on_ball_reset_matches_goal(
    event: &DodgeResetEvent,
    goal: &GoalContextEvent,
    max_event_to_goal_seconds: f32,
) -> bool {
    if !event.on_ball
        || event.is_team_0 != goal.scoring_team_is_team_0
        || !event_time_is_in_goal_play(event.time, goal)
        || event.frame > goal.frame
        || goal.time - event.time > max_event_to_goal_seconds
    {
        return false;
    }
    goal.scorer_last_touch
        .as_ref()
        .is_some_and(|touch| scoring_touch_matches_dodge_reset(touch, event))
}

pub(super) fn scoring_dodge_touch_matches_on_ball_reset_goal(
    touch_event: &TouchClassificationEvent,
    reset_event: &DodgeResetEvent,
    goal: &GoalContextEvent,
    max_event_to_goal_seconds: f32,
) -> bool {
    let Some(touch) = goal.scorer_last_touch.as_ref() else {
        return false;
    };
    scoring_on_ball_reset_matches_goal(reset_event, goal, max_event_to_goal_seconds)
        && scoring_touch_is_dodge(touch_event, touch, goal)
}

pub(super) fn scoring_touch_is_dodge(
    candidate: &TouchClassificationEvent,
    touch: &GoalTouchContext,
    goal: &GoalContextEvent,
) -> bool {
    // Joining by touch identity is exact; player + frame remains as a fallback
    // for data serialized before touch ids existed.
    let same_touch = match (candidate.touch_id, touch.touch_id) {
        (Some(candidate_id), Some(touch_id)) => candidate_id == touch_id,
        _ => {
            candidate.player == touch.player
                && (candidate.frame == touch.frame
                    || (candidate.time - touch.time).abs() <= SCORING_TOUCH_MATCH_EPSILON_SECONDS)
        }
    };
    same_touch
        && candidate.is_team_0 == goal.scoring_team_is_team_0
        && candidate.has_tag("dodge_state", FLIP_INTO_BALL_DODGE_STATE_LABEL)
}

fn scoring_touch_matches_dodge_reset(touch: &GoalTouchContext, event: &DodgeResetEvent) -> bool {
    touch.player == event.player
        && (touch.frame == event.frame
            || (touch.time - event.time).abs() <= SCORING_TOUCH_MATCH_EPSILON_SECONDS)
}

pub(super) fn pass_event_matches_goal(event: &PassEvent, goal: &GoalContextEvent) -> bool {
    event.is_team_0 == goal.scoring_team_is_team_0
        && event_time_is_in_goal_play(event.time, goal)
        && event.frame <= goal.frame
        && is_scoring_touch(&event.receiver, event.frame, goal)
}

/// Whether `player`'s touch on `frame` is the goal scorer's final touch.
pub(super) fn is_scoring_touch(player: &PlayerId, frame: usize, goal: &GoalContextEvent) -> bool {
    goal.scorer.as_ref() == Some(player)
        && goal
            .scorer_last_touch
            .as_ref()
            .is_some_and(|touch| &touch.player == player && touch.frame == frame)
}

/// Tags goals scored by the point mechanic's own touch: the event must be the
/// scorer's final touch.
pub(super) fn tag_goals_by_scoring_touch_event<E: GoalMechanicPointEvent>(
    goals: &[GoalContextEvent],
    events: &[E],
    kind: GoalTagKind,
    max_event_to_goal_seconds: f32,
) -> Vec<GoalTagAssignment> {
    tag_goals_by_point_mechanic_event_matching(
        goals,
        events,
        kind,
        max_event_to_goal_seconds,
        |event, goal| is_scoring_touch(event.event_player(), event.event_frame(), goal),
    )
}

pub(super) fn tag_goals_by_air_dribble_event(
    goals: &[GoalContextEvent],
    events: &[BallCarryEvent],
    max_end_to_goal_seconds: f32,
) -> Vec<GoalTagAssignment> {
    let mut tags = Vec::new();
    for (goal_index, goal) in goals.iter().enumerate() {
        let ctx = GoalTaggingContext { goal_index };
        let Some((event_index, event)) = events
            .iter()
            .enumerate()
            .filter(|(_, event)| air_dribble_event_matches_goal(event, goal))
            .filter(|(_, event)| goal.time - event.end_time <= max_end_to_goal_seconds)
            .max_by(|left, right| {
                left.1
                    .end_time
                    .total_cmp(&right.1.end_time)
                    .then_with(|| left.1.end_frame.cmp(&right.1.end_frame))
            })
        else {
            continue;
        };

        tags.push(mechanic_goal_tag(
            ctx,
            GoalTagKind::AirDribbleGoal,
            1.0,
            mechanic_goal_performer(goal, &event.player_id),
            mechanic_goal_modifiers(goal, &event.player_id),
            mechanic_goal_evidence(goal, air_dribble_evidence(event)),
            vec![GoalTagEventRef {
                stream: GoalTagEventStream::BallCarry,
                index: event_index,
            }],
            Vec::new(),
        ));
    }
    tags
}

pub(super) fn air_dribble_event_matches_goal(
    event: &BallCarryEvent,
    goal: &GoalContextEvent,
) -> bool {
    event.kind == BallCarryKind::AirDribble
        && event.is_team_0 == goal.scoring_team_is_team_0
        && event_time_is_in_goal_play(event.start_time, goal)
        && event_time_is_in_goal_play(event.end_time, goal)
        && event.end_frame <= goal.frame
}

pub(crate) fn bump_event_matches_goal(
    arena: &ArenaGeometry,
    event: &BumpEvent,
    goal: &GoalContextEvent,
) -> bool {
    !event.is_team_bump
        && event.initiator_is_team_0 == goal.scoring_team_is_team_0
        && event.victim_is_team_0 != goal.scoring_team_is_team_0
        && event_time_is_in_goal_play(event.time, goal)
        && event.frame <= goal.frame
        && bump_precedes_or_clears_scoring_touch(arena, event, goal)
}

/// A bump can only have enabled the goal if it came before the scoring touch,
/// or, after it, took out a defender nearer the goal than the ball was. The
/// ball between the scoring touch and the goal is taken on the straight line
/// from its touch position to its goal position.
fn bump_precedes_or_clears_scoring_touch(
    arena: &ArenaGeometry,
    event: &BumpEvent,
    goal: &GoalContextEvent,
) -> bool {
    let Some(touch) = goal.scorer_last_touch.as_ref() else {
        return false;
    };
    if event.time <= touch.time + SCORING_TOUCH_MATCH_EPSILON_SECONDS {
        return true;
    }
    let (Some(touch_ball), Some(goal_ball)) = (touch.ball_position, goal.ball_position) else {
        return false;
    };
    let flight = (goal.time - touch.time).max(f32::EPSILON);
    let progress = ((event.time - touch.time) / flight).clamp(0.0, 1.0);
    let ball = position_to_vec(touch_ball).lerp(position_to_vec(goal_ball), progress);
    let distance_to_goal = |position: glam::Vec3| {
        glam::Vec2::new(
            position.x,
            arena.goal_y() - normalized_y(goal.scoring_team_is_team_0, position),
        )
        .length()
    };
    distance_to_goal(glam::Vec3::from_array(event.victim_position)) < distance_to_goal(ball)
}

pub(super) fn demo_event_matches_goal(event: &DemolitionEvent, goal: &GoalContextEvent) -> bool {
    // Replay-authored demolition events can land just after the goal context
    // frame even when the demo belongs to the scoring play.
    event.attacker_is_team_0 == Some(goal.scoring_team_is_team_0)
        && event_time_is_in_goal_play(event.time, goal)
}

fn event_time_is_in_goal_play(event_time: f32, goal: &GoalContextEvent) -> bool {
    if event_time > goal.time + MAX_EVENT_AFTER_GOAL_SECONDS {
        return false;
    }

    if event_time <= goal.time
        && let Some(time_after_kickoff) = goal.time_after_kickoff
    {
        let event_to_goal_seconds = goal.time - event_time;
        if event_to_goal_seconds > time_after_kickoff + GOAL_KICKOFF_BOUNDARY_EPSILON_SECONDS {
            return false;
        }
    }

    true
}

pub(super) fn position_to_vec(position: GoalContextPosition) -> glam::Vec3 {
    glam::Vec3::new(position.x, position.y, position.z)
}

pub(super) fn goal_context_evidence(goal: &GoalContextEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::GoalContext,
        time: goal.time,
        frame: goal.frame,
        player: goal.scorer.clone(),
        player_position: goal.scorer.as_ref().and_then(|scorer| {
            goal.players
                .iter()
                .find(|player| &player.player == scorer)
                .and_then(|player| player.position)
        }),
    }
}

pub(super) fn last_touch_evidence(touch: &GoalTouchContext) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::ScorerLastTouch,
        time: touch.time,
        frame: touch.frame,
        player: Some(touch.player.clone()),
        player_position: None,
    }
}

pub(super) fn leadup_touch_evidence(touch: &TouchClassificationEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::LeadupTouch,
        time: touch.time,
        frame: touch.frame,
        player: Some(touch.player.clone()),
        player_position: touch
            .ball_position
            .map(|ball_position| GoalContextPosition {
                x: ball_position[0],
                y: ball_position[1],
                z: ball_position[2],
            }),
    }
}

pub(super) fn defender_evidence(
    player: &GoalPlayerContext,
    goal: &GoalContextEvent,
) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::DefenderPosition,
        time: goal.time,
        frame: goal.frame,
        player: Some(player.player.clone()),
        player_position: player.position,
    }
}

pub(super) fn goal_buildup_evidence(goal: &GoalContextEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::GoalBuildup,
        time: goal.time,
        frame: goal.frame,
        player: goal.scorer.clone(),
        player_position: goal.scorer.as_ref().and_then(|scorer| {
            goal.players
                .iter()
                .find(|player| &player.player == scorer)
                .and_then(|player| player.position)
        }),
    }
}

pub(super) fn point_mechanic_evidence(event: &impl GoalMechanicPointEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: event.evidence_kind(),
        time: event.event_time(),
        frame: event.event_frame(),
        player: Some(event.event_player().clone()),
        player_position: None,
    }
}

pub(super) fn pass_evidence(event: &PassEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::Pass,
        time: event.time,
        frame: event.frame,
        player: Some(event.passer.clone()),
        player_position: event.passer_position.map(|position| GoalContextPosition {
            x: position[0],
            y: position[1],
            z: position[2],
        }),
    }
}

pub(super) fn air_dribble_evidence(event: &BallCarryEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::AirDribble,
        time: event.end_time,
        frame: event.end_frame,
        player: Some(event.player_id.clone()),
        player_position: Some(GoalContextPosition {
            x: event.end_position[0],
            y: event.end_position[1],
            z: event.end_position[2],
        }),
    }
}

pub(super) fn flip_into_ball_evidence(event: &TouchClassificationEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::FlipIntoBall,
        time: event.time,
        frame: event.frame,
        player: Some(event.player.clone()),
        player_position: event.player_position.map(|position| GoalContextPosition {
            x: position[0],
            y: position[1],
            z: position[2],
        }),
    }
}

pub(super) fn dodge_reset_evidence(event: &DodgeResetEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::FlipReset,
        time: event.time,
        frame: event.frame,
        player: Some(event.player.clone()),
        player_position: event.player_position.map(|position| GoalContextPosition {
            x: position[0],
            y: position[1],
            z: position[2],
        }),
    }
}

pub(super) fn bump_evidence(event: &BumpEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::Bump,
        time: event.time,
        frame: event.frame,
        player: Some(event.initiator.clone()),
        player_position: Some(GoalContextPosition {
            x: event.initiator_position[0],
            y: event.initiator_position[1],
            z: event.initiator_position[2],
        }),
    }
}

pub(super) fn demo_evidence(event: &DemolitionEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::Demo,
        time: event.time,
        frame: event.frame,
        player: Some(event.attacker.clone()),
        player_position: event.attacker_position.map(|position| GoalContextPosition {
            x: position[0],
            y: position[1],
            z: position[2],
        }),
    }
}

pub(super) fn half_volley_evidence(candidate: &HalfVolleyEvent) -> GoalTagEvidence {
    GoalTagEvidence {
        kind: GoalTagEvidenceKind::HalfVolley,
        time: candidate.time,
        frame: candidate.frame,
        player: Some(candidate.player.clone()),
        player_position: candidate
            .player_position
            .map(|position| GoalContextPosition {
                x: position[0],
                y: position[1],
                z: position[2],
            }),
    }
}

pub(super) fn mechanic_goal_modifiers(
    goal: &GoalContextEvent,
    mechanic_player: &PlayerId,
) -> Vec<GoalTagModifier> {
    if goal
        .scorer
        .as_ref()
        .is_some_and(|scorer| scorer == mechanic_player)
    {
        vec![GoalTagModifier::ByScorer]
    } else {
        Vec::new()
    }
}

pub(super) fn mechanic_goal_performer(
    goal: &GoalContextEvent,
    mechanic_player: &PlayerId,
) -> GoalTagPerformer {
    if goal
        .scorer
        .as_ref()
        .is_some_and(|scorer| scorer == mechanic_player)
    {
        GoalTagPerformer::Scorer
    } else {
        GoalTagPerformer::Teammate
    }
}

pub(super) fn mechanic_goal_evidence(
    goal: &GoalContextEvent,
    mechanic_evidence: GoalTagEvidence,
) -> Vec<GoalTagEvidence> {
    let mut evidence = vec![mechanic_evidence, goal_context_evidence(goal)];
    if let Some(touch) = goal.scorer_last_touch.as_ref() {
        evidence.push(last_touch_evidence(touch));
    }
    evidence
}

pub(super) fn goal_tag(
    ctx: GoalTaggingContext,
    kind: GoalTagKind,
    confidence: f32,
    evidence: Vec<GoalTagEvidence>,
) -> GoalTagAssignment {
    goal_tag_with_modifiers(ctx, kind, confidence, Vec::new(), evidence, Vec::new())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn mechanic_goal_tag(
    ctx: GoalTaggingContext,
    kind: GoalTagKind,
    confidence: f32,
    performer: GoalTagPerformer,
    modifiers: Vec<GoalTagModifier>,
    evidence: Vec<GoalTagEvidence>,
    related_events: Vec<GoalTagEventRef>,
    details: Vec<GoalTagDetail>,
) -> GoalTagAssignment {
    goal_tag_with_metadata(
        ctx,
        kind,
        GoalTagMetadata {
            confidence,
            performer: Some(performer),
            modifiers,
            related_events,
            details,
            evidence,
        },
    )
}

pub(super) fn goal_tag_with_modifiers(
    ctx: GoalTaggingContext,
    kind: GoalTagKind,
    confidence: f32,
    modifiers: Vec<GoalTagModifier>,
    evidence: Vec<GoalTagEvidence>,
    related_events: Vec<GoalTagEventRef>,
) -> GoalTagAssignment {
    goal_tag_with_metadata(
        ctx,
        kind,
        GoalTagMetadata {
            confidence,
            performer: None,
            modifiers,
            related_events,
            details: Vec::new(),
            evidence,
        },
    )
}

pub(super) fn goal_tag_with_metadata(
    ctx: GoalTaggingContext,
    kind: GoalTagKind,
    metadata: GoalTagMetadata,
) -> GoalTagAssignment {
    GoalTagAssignment {
        goal_index: ctx.goal_index,
        tag: GoalTag::from_parts(kind, metadata),
    }
}
