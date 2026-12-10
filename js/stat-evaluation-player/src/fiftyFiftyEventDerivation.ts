import type { FiftyFiftyEvent } from "./generated/FiftyFiftyEvent.ts";
import type { FiftyFiftyPlayerStats } from "./generated/FiftyFiftyPlayerStats.ts";
import type { FiftyFiftyTeamStats } from "./generated/FiftyFiftyTeamStats.ts";
import type { LabeledCounts } from "./generated/LabeledCounts.ts";
import type { StatLabel } from "./generated/StatLabel.ts";
import type { StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { cloneLabeledCounts, incrementLabeledCounts, remoteIdKey } from "./derivationUtils.ts";

type FiftyFiftyPlayerStatsWithLabels = FiftyFiftyPlayerStats & {
  labeled_event_counts?: LabeledCounts;
};

function defaultFiftyFiftyTeamStats(): FiftyFiftyTeamStats {
  return {
    count: 0,
    wins: 0,
    losses: 0,
    neutral_outcomes: 0,
    kickoff_count: 0,
    kickoff_wins: 0,
    kickoff_losses: 0,
    kickoff_neutral_outcomes: 0,
    possession_after_count: 0,
    opponent_possession_after_count: 0,
    neutral_possession_after_count: 0,
    kickoff_possession_after_count: 0,
    kickoff_opponent_possession_after_count: 0,
    kickoff_neutral_possession_after_count: 0,
  };
}

function defaultFiftyFiftyPlayerStats(): FiftyFiftyPlayerStatsWithLabels {
  return {
    count: 0,
    wins: 0,
    losses: 0,
    neutral_outcomes: 0,
    kickoff_count: 0,
    kickoff_wins: 0,
    kickoff_losses: 0,
    kickoff_neutral_outcomes: 0,
    possession_after_count: 0,
    kickoff_possession_after_count: 0,
  };
}

function sortFiftyFiftyEvents(events: readonly FiftyFiftyEvent[]): FiftyFiftyEvent[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
      if (left.event.resolve_frame !== right.event.resolve_frame) {
        return left.event.resolve_frame - right.event.resolve_frame;
      }
      if (left.event.resolve_time !== right.event.resolve_time) {
        return left.event.resolve_time - right.event.resolve_time;
      }
      return left.index - right.index;
    })
    .map(({ event }) => event);
}

function phaseLabel(isKickoff: boolean): StatLabel {
  return { key: "phase", value: isKickoff ? "kickoff" : "open_play" };
}

function playerOutcomeLabel(
  playerTeamIsTeam0: boolean,
  winningTeamIsTeam0: boolean | null,
): StatLabel {
  if (winningTeamIsTeam0 == null) {
    return { key: "outcome", value: "neutral" };
  }
  return { key: "outcome", value: winningTeamIsTeam0 === playerTeamIsTeam0 ? "win" : "loss" };
}

function playerPossessionLabel(
  playerTeamIsTeam0: boolean,
  possessionTeamIsTeam0: boolean | null,
): StatLabel {
  if (possessionTeamIsTeam0 == null) {
    return { key: "possession_after", value: "neutral" };
  }
  return {
    key: "possession_after",
    value: possessionTeamIsTeam0 === playerTeamIsTeam0 ? "self" : "opponent",
  };
}

function playerDodgeStateLabel(playerTeamIsTeam0: boolean, event: FiftyFiftyEvent): StatLabel {
  const dodgeContact = playerTeamIsTeam0
    ? event.team_zero_dodge_contact
    : event.team_one_dodge_contact;
  return { key: "dodge_state", value: dodgeContact ? "dodge" : "no_dodge" };
}

function incrementLabels(
  stats: FiftyFiftyPlayerStatsWithLabels,
  labels: readonly StatLabel[],
): void {
  const labeledCounts = (stats.labeled_event_counts ??= { entries: [] });
  incrementLabeledCounts(labeledCounts, labels);
}

function applyFiftyFiftyTeamEvent(
  stats: FiftyFiftyTeamStats,
  teamIsTeam0: boolean,
  event: FiftyFiftyEvent,
): void {
  stats.count += 1;
  if (event.winning_team_is_team_0 == null) {
    stats.neutral_outcomes += 1;
  } else if (event.winning_team_is_team_0 === teamIsTeam0) {
    stats.wins += 1;
  } else {
    stats.losses += 1;
  }

  if (event.possession_team_is_team_0 == null) {
    stats.neutral_possession_after_count += 1;
  } else if (event.possession_team_is_team_0 === teamIsTeam0) {
    stats.possession_after_count += 1;
  } else {
    stats.opponent_possession_after_count += 1;
  }

  if (event.is_kickoff) {
    stats.kickoff_count += 1;
    if (event.winning_team_is_team_0 == null) {
      stats.kickoff_neutral_outcomes += 1;
    } else if (event.winning_team_is_team_0 === teamIsTeam0) {
      stats.kickoff_wins += 1;
    } else {
      stats.kickoff_losses += 1;
    }

    if (event.possession_team_is_team_0 == null) {
      stats.kickoff_neutral_possession_after_count += 1;
    } else if (event.possession_team_is_team_0 === teamIsTeam0) {
      stats.kickoff_possession_after_count += 1;
    } else {
      stats.kickoff_opponent_possession_after_count += 1;
    }
  }
}

function applyFiftyFiftyPlayerEvent(
  stats: FiftyFiftyPlayerStatsWithLabels,
  playerTeamIsTeam0: boolean,
  event: FiftyFiftyEvent,
): void {
  incrementLabels(stats, [
    phaseLabel(event.is_kickoff),
    playerOutcomeLabel(playerTeamIsTeam0, event.winning_team_is_team_0),
    playerPossessionLabel(playerTeamIsTeam0, event.possession_team_is_team_0),
    playerDodgeStateLabel(playerTeamIsTeam0, event),
  ]);

  stats.count += 1;
  if (event.winning_team_is_team_0 == null) {
    stats.neutral_outcomes += 1;
  } else if (event.winning_team_is_team_0 === playerTeamIsTeam0) {
    stats.wins += 1;
  } else {
    stats.losses += 1;
  }
  if (event.possession_team_is_team_0 === playerTeamIsTeam0) {
    stats.possession_after_count += 1;
  }
  if (event.is_kickoff) {
    stats.kickoff_count += 1;
    if (event.winning_team_is_team_0 == null) {
      stats.kickoff_neutral_outcomes += 1;
    } else if (event.winning_team_is_team_0 === playerTeamIsTeam0) {
      stats.kickoff_wins += 1;
    } else {
      stats.kickoff_losses += 1;
    }
    if (event.possession_team_is_team_0 === playerTeamIsTeam0) {
      stats.kickoff_possession_after_count += 1;
    }
  }
}

const EMPTY_FIFTY_FIFTY_PLAYER_STATS: FiftyFiftyPlayerStats = defaultFiftyFiftyPlayerStats();
const EMPTY_FIFTY_FIFTY_TEAM_STATS: FiftyFiftyTeamStats = defaultFiftyFiftyTeamStats();

function snapshotFiftyFiftyPlayerStats(
  source: FiftyFiftyPlayerStatsWithLabels,
): FiftyFiftyPlayerStats {
  const copy: FiftyFiftyPlayerStatsWithLabels = { ...source };
  if (source.labeled_event_counts) {
    copy.labeled_event_counts = cloneLabeledCounts(source.labeled_event_counts);
  }
  return copy;
}

export function applyFiftyFiftyEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createFiftyFiftyEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createFiftyFiftyEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const events = sortFiftyFiftyEvents(statsEventPayloads(timeline, "fifty_fifty"));

  let eventIndex = 0;
  const teamZero = defaultFiftyFiftyTeamStats();
  const teamOne = defaultFiftyFiftyTeamStats();
  let teamZeroSnapshot: FiftyFiftyTeamStats = EMPTY_FIFTY_FIFTY_TEAM_STATS;
  let teamOneSnapshot: FiftyFiftyTeamStats = EMPTY_FIFTY_FIFTY_TEAM_STATS;
  const players = new Map<string, FiftyFiftyPlayerStatsWithLabels>();
  const playerSnapshots = new Map<string, FiftyFiftyPlayerStats>();

  return {
    applyFrame(frame: StatsFrame): void {
      let changed = false;
      while (
        eventIndex < events.length &&
        events[eventIndex]!.resolve_frame <= frame.frame_number
      ) {
        const event = events[eventIndex] as FiftyFiftyEvent;
        applyFiftyFiftyTeamEvent(teamZero, true, event);
        applyFiftyFiftyTeamEvent(teamOne, false, event);
        if (event.team_zero_player != null) {
          const playerKey = remoteIdKey(event.team_zero_player);
          let stats = players.get(playerKey);
          if (!stats) {
            stats = defaultFiftyFiftyPlayerStats();
            players.set(playerKey, stats);
          }
          applyFiftyFiftyPlayerEvent(stats, true, event);
          playerSnapshots.set(playerKey, snapshotFiftyFiftyPlayerStats(stats));
        }
        if (event.team_one_player != null) {
          const playerKey = remoteIdKey(event.team_one_player);
          let stats = players.get(playerKey);
          if (!stats) {
            stats = defaultFiftyFiftyPlayerStats();
            players.set(playerKey, stats);
          }
          applyFiftyFiftyPlayerEvent(stats, false, event);
          playerSnapshots.set(playerKey, snapshotFiftyFiftyPlayerStats(stats));
        }
        changed = true;
        eventIndex += 1;
      }

      if (changed) {
        teamZeroSnapshot = { ...teamZero };
        teamOneSnapshot = { ...teamOne };
      }

      frame.team_zero.fifty_fifty = teamZeroSnapshot;
      frame.team_one.fifty_fifty = teamOneSnapshot;
      const framePlayers = frame.players;
      if (playerSnapshots.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          framePlayers[index]!.fifty_fifty = EMPTY_FIFTY_FIFTY_PLAYER_STATS;
        }
        return;
      }
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        player.fifty_fifty =
          playerSnapshots.get(remoteIdKey(player.player_id)) ?? EMPTY_FIFTY_FIFTY_PLAYER_STATS;
      }
    },
  };
}
