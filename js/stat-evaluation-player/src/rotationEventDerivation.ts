import type { FirstManChangeEvent } from "./generated/FirstManChangeEvent.ts";
import type { RotationPlayerStats } from "./generated/RotationPlayerStats.ts";
import type { RotationTeamStats } from "./generated/RotationTeamStats.ts";
import type { RotationRoleEvent, StatsFrame, MaterializedStatsTimeline } from "./statsTimeline.ts";
import { statsEventPayloads } from "./statsTimeline.ts";
import { addF32, remoteIdKey } from "./derivationUtils.ts";

interface RotationPlayerState {
  currentFirstManStintTime: number;
  lastFirstManEndTime: number | null;
  stats: RotationPlayerStats;
}

interface ActiveRoleSpan {
  event: RotationRoleEvent;
  playerKey: string;
  credited: number;
}

function defaultRotationPlayerStats(): RotationPlayerStats {
  return {
    active_game_time: 0,
    time_first_man: 0,
    time_second_man: 0,
    time_third_man: 0,
    time_ambiguous_role: 0,
    longest_first_man_stint_time: 0,
    first_man_stint_count: 0,
    became_first_man_count: 0,
    lost_first_man_count: 0,
    current_role_state: "unknown",
  };
}

function defaultRotationTeamStats(): RotationTeamStats {
  return {
    first_man_changes_for_team: 0,
    rotation_count: 0,
  };
}

function sortRotationEvents<T extends { time: number; frame: number }>(events: readonly T[]): T[] {
  return events
    .map((event, index) => ({ event, index }))
    .sort((left, right) => {
      if (left.event.frame !== right.event.frame) {
        return left.event.frame - right.event.frame;
      }
      if (left.event.time !== right.event.time) {
        return left.event.time - right.event.time;
      }
      return left.index - right.index;
    })
    .map(({ event }) => event);
}

/**
 * Credit a portion of a role span to the player's stats. Mirrors the Rust
 * `RotationStatsAccumulator`: first-man stints continue while the gap between
 * consecutive first-man spans stays within the configured grace, and partial
 * credits of one open span extend the same stint.
 */
function creditRoleSpan(
  state: RotationPlayerState,
  event: RotationRoleEvent,
  delta: number,
  creditedThroughTime: number,
  firstManStintEndGraceSeconds: number,
): void {
  const stats = state.stats;
  stats.active_game_time = addF32(stats.active_game_time, delta);
  stats.current_role_state = event.state;
  switch (event.state) {
    case "first_man": {
      const continuesStint =
        state.lastFirstManEndTime !== null &&
        event.time - state.lastFirstManEndTime <= firstManStintEndGraceSeconds;
      if (continuesStint) {
        state.currentFirstManStintTime = addF32(state.currentFirstManStintTime, delta);
      } else {
        state.currentFirstManStintTime = delta;
        stats.first_man_stint_count += 1;
      }
      state.lastFirstManEndTime = creditedThroughTime;
      stats.longest_first_man_stint_time = Math.max(
        stats.longest_first_man_stint_time,
        state.currentFirstManStintTime,
      );
      stats.time_first_man = addF32(stats.time_first_man, delta);
      break;
    }
    case "second_man":
      stats.time_second_man = addF32(stats.time_second_man, delta);
      break;
    case "third_man":
      stats.time_third_man = addF32(stats.time_third_man, delta);
      break;
    case "ambiguous":
      stats.time_ambiguous_role = addF32(stats.time_ambiguous_role, delta);
      break;
    case "unknown":
      break;
  }
}

function creditedDurationThroughFrame(event: RotationRoleEvent, frame: StatsFrame): number {
  if (frame.frame_number >= event.end_frame) {
    return event.duration;
  }
  const totalTime = event.end_time - event.time;
  if (totalTime <= 0) {
    return 0;
  }
  const elapsedTime = Math.max(0, frame.time - event.time);
  return event.duration * Math.min(1, elapsedTime / totalTime);
}

function getRotationPlayerStateByKey(
  players: Map<string, RotationPlayerState>,
  playerKey: string,
): RotationPlayerState {
  let playerState = players.get(playerKey);
  if (!playerState) {
    playerState = {
      currentFirstManStintTime: 0,
      lastFirstManEndTime: null,
      stats: defaultRotationPlayerStats(),
    };
    players.set(playerKey, playerState);
  }
  return playerState;
}

function applyFirstManChangeEvent(
  stats: RotationTeamStats,
  players: Map<string, RotationPlayerState>,
  event: FirstManChangeEvent,
): void {
  stats.first_man_changes_for_team += 1;
  stats.rotation_count += 1;
  getRotationPlayerStateByKey(
    players,
    remoteIdKey(event.previous_first_man),
  ).stats.lost_first_man_count += 1;
  getRotationPlayerStateByKey(
    players,
    remoteIdKey(event.next_first_man),
  ).stats.became_first_man_count += 1;
}

const EMPTY_ROTATION_PLAYER_STATS: RotationPlayerStats = defaultRotationPlayerStats();
const EMPTY_ROTATION_TEAM_STATS: RotationTeamStats = defaultRotationTeamStats();

export function applyRotationEventDerivedStats(
  timeline: MaterializedStatsTimeline,
): MaterializedStatsTimeline {
  const accumulator = createRotationEventDerivedStatsAccumulator(timeline);

  for (const frame of timeline.frames) {
    accumulator.applyFrame(frame);
  }

  return timeline;
}

export function createRotationEventDerivedStatsAccumulator(timeline: MaterializedStatsTimeline): {
  applyFrame(frame: StatsFrame): void;
} {
  const roleEvents = sortRotationEvents(statsEventPayloads(timeline, "rotation_role"));
  const changeEvents = sortRotationEvents(statsEventPayloads(timeline, "first_man_change"));
  const firstManStintEndGraceSeconds = timeline.config.rotation_first_man_stint_end_grace_seconds;

  let roleEventIndex = 0;
  const activeRoleSpans: ActiveRoleSpan[] = [];
  let changeEventIndex = 0;
  const players = new Map<string, RotationPlayerState>();
  const playerSnapshots = new Map<string, RotationPlayerStats>();
  const dirtyPlayerKeys = new Set<string>();
  const teamZero = defaultRotationTeamStats();
  const teamOne = defaultRotationTeamStats();
  let teamZeroSnapshot: RotationTeamStats = EMPTY_ROTATION_TEAM_STATS;
  let teamOneSnapshot: RotationTeamStats = EMPTY_ROTATION_TEAM_STATS;

  return {
    applyFrame(frame: StatsFrame): void {
      while (
        roleEventIndex < roleEvents.length &&
        roleEvents[roleEventIndex]!.frame <= frame.frame_number
      ) {
        const event = roleEvents[roleEventIndex]!;
        activeRoleSpans.push({
          event,
          playerKey: remoteIdKey(event.player),
          credited: 0,
        });
        roleEventIndex += 1;
      }

      let writeIndex = 0;
      for (let index = 0; index < activeRoleSpans.length; index += 1) {
        const entry = activeRoleSpans[index]!;
        const targetDuration = creditedDurationThroughFrame(entry.event, frame);
        const delta = targetDuration - entry.credited;
        if (delta > 0) {
          entry.credited = targetDuration;
          const creditedThroughTime =
            frame.frame_number >= entry.event.end_frame
              ? entry.event.end_time
              : Math.min(frame.time, entry.event.end_time);
          creditRoleSpan(
            getRotationPlayerStateByKey(players, entry.playerKey),
            entry.event,
            delta,
            creditedThroughTime,
            firstManStintEndGraceSeconds,
          );
          dirtyPlayerKeys.add(entry.playerKey);
        }
        if (frame.frame_number < entry.event.end_frame) {
          activeRoleSpans[writeIndex] = entry;
          writeIndex += 1;
        }
      }
      activeRoleSpans.length = writeIndex;

      let teamZeroDirty = false;
      let teamOneDirty = false;
      while (
        changeEventIndex < changeEvents.length &&
        changeEvents[changeEventIndex]!.frame <= frame.frame_number
      ) {
        const event = changeEvents[changeEventIndex]!;
        applyFirstManChangeEvent(event.is_team_0 ? teamZero : teamOne, players, event);
        if (event.is_team_0) {
          teamZeroDirty = true;
        } else {
          teamOneDirty = true;
        }
        dirtyPlayerKeys.add(remoteIdKey(event.previous_first_man));
        dirtyPlayerKeys.add(remoteIdKey(event.next_first_man));
        changeEventIndex += 1;
      }

      if (teamZeroDirty) {
        teamZeroSnapshot = {
          first_man_changes_for_team: teamZero.first_man_changes_for_team,
          rotation_count: teamZero.rotation_count,
        };
      }
      if (teamOneDirty) {
        teamOneSnapshot = {
          first_man_changes_for_team: teamOne.first_man_changes_for_team,
          rotation_count: teamOne.rotation_count,
        };
      }
      if (dirtyPlayerKeys.size > 0) {
        for (const playerKey of dirtyPlayerKeys) {
          const playerState = players.get(playerKey);
          if (playerState) {
            playerSnapshots.set(playerKey, { ...playerState.stats });
          }
        }
        dirtyPlayerKeys.clear();
      }

      frame.team_zero.rotation = teamZeroSnapshot;
      frame.team_one.rotation = teamOneSnapshot;
      const framePlayers = frame.players;
      if (playerSnapshots.size === 0) {
        for (let index = 0; index < framePlayers.length; index += 1) {
          framePlayers[index]!.rotation = EMPTY_ROTATION_PLAYER_STATS;
        }
        return;
      }
      for (let index = 0; index < framePlayers.length; index += 1) {
        const player = framePlayers[index]!;
        player.rotation =
          playerSnapshots.get(remoteIdKey(player.player_id)) ?? EMPTY_ROTATION_PLAYER_STATS;
      }
    },
  };
}
