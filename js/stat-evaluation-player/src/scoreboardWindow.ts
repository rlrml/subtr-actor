import { getTeamClass } from "./statModules.ts";
import { getStatsFrameForReplayFrame, type StatsFrameLookup } from "./statsTimeline.ts";
import type { StatsReplayPlayer } from "./statsReplayPlayer.ts";

export function normalizeThreatProbability(value: number | null | undefined): number | null {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    return null;
  }
  return Math.max(0, Math.min(1, value));
}

export function formatThreatProbability(value: number | null | undefined): string {
  const normalized = normalizeThreatProbability(value);
  return normalized === null ? "--" : `${(normalized * 100).toFixed(1)}%`;
}

export interface ScoreboardWindowOptions {
  readonly body: HTMLDivElement;
  getReplayPlayer(): StatsReplayPlayer | null;
  getStatsFrameLookup(): StatsFrameLookup | null;
}

export class ScoreboardWindowController {
  private lastRenderKey: string | null = null;

  constructor(private readonly options: ScoreboardWindowOptions) {}

  render(frameIndex = this.options.getReplayPlayer()?.getState().frameIndex ?? 0): void {
    const { body } = this.options;
    const statsFrameLookup = this.options.getStatsFrameLookup();
    const frame = statsFrameLookup
      ? getStatsFrameForReplayFrame(statsFrameLookup, frameIndex)
      : null;
    const replay = this.options.getReplayPlayer()?.replay ?? null;
    if (!frame || !replay) {
      if (this.lastRenderKey === "empty" && body.childElementCount > 0) {
        return;
      }
      this.lastRenderKey = "empty";
      body.replaceChildren();
      const empty = document.createElement("p");
      empty.className = "scoreboard-empty";
      empty.textContent = "Load a replay to show the scoreboard.";
      body.append(empty);
      return;
    }

    const goalsZero = formatScoreboardInteger(frame.team_zero?.core.goals);
    const goalsOne = formatScoreboardInteger(frame.team_one?.core.goals);
    const showThreat = replay.players.length === 4;
    let renderKey: string;
    if (showThreat) {
      const t0 = normalizeThreatProbability(frame.team_zero?.expected_goals.current_threat);
      const t1 = normalizeThreatProbability(frame.team_one?.expected_goals.current_threat);
      const xg0 = formatExpectedGoals(frame.team_zero?.expected_goals.xg);
      const xg1 = formatExpectedGoals(frame.team_one?.expected_goals.xg);
      const e0 = frame.team_zero?.expected_goals.evaluated_touch_count ?? 0;
      const u0 = frame.team_zero?.expected_goals.unavailable_touch_count ?? 0;
      const e1 = frame.team_one?.expected_goals.evaluated_touch_count ?? 0;
      const u1 = frame.team_one?.expected_goals.unavailable_touch_count ?? 0;
      renderKey = `${goalsZero}|${goalsOne}|1|${t0 ?? ""}|${t1 ?? ""}|${xg0}|${xg1}|${e0}|${u0}|${e1}|${u1}`;
    } else {
      renderKey = `${goalsZero}|${goalsOne}|0`;
    }
    if (this.lastRenderKey === renderKey && body.childElementCount > 0) {
      return;
    }
    this.lastRenderKey = renderKey;
    body.replaceChildren();

    const header = document.createElement("div");
    header.className = "scoreboard-scoreline";
    header.append(
      createScoreboardGoalValue(frame.team_zero?.core.goals, true),
      createScoreboardDivider(),
      createScoreboardGoalValue(frame.team_one?.core.goals, false),
    );

    body.append(header);
    if (showThreat) {
      const readout = createThreatReadout(
        frame.team_zero?.expected_goals.current_threat,
        frame.team_one?.expected_goals.current_threat,
        frame.team_zero?.expected_goals.xg,
        frame.team_one?.expected_goals.xg,
      );
      readout.title += [frame.team_zero, frame.team_one]
        .map((team, index) => {
          const evaluated = team?.expected_goals.evaluated_touch_count ?? 0;
          const unavailable = team?.expected_goals.unavailable_touch_count ?? 0;
          return ` ${index === 0 ? "Blue" : "Orange"}: ${evaluated}/${evaluated + unavailable} touches evaluated.`;
        })
        .join("");
      body.append(readout);
    }
  }
}

function createThreatReadout(
  teamZeroThreat: number | null | undefined,
  teamOneThreat: number | null | undefined,
  teamZeroExpectedGoals: number | null | undefined,
  teamOneExpectedGoals: number | null | undefined,
): HTMLElement {
  const readout = document.createElement("section");
  readout.className = "scoreboard-threat";
  readout.title =
    "Current values are each team's probability of scoring within five seconds. " +
    "Expected goals sums scoring probabilities evaluated before each touch; " +
    "the chance ends at the next own-team touch, a goal, a stoppage, or ten seconds.";

  const values = document.createElement("div");
  values.className = "scoreboard-threat-values";
  values.append(
    createThreatValue(teamZeroThreat, true),
    createThreatLabel(),
    createThreatValue(teamOneThreat, false),
  );

  const meter = document.createElement("div");
  meter.className = "scoreboard-threat-meter";
  meter.setAttribute("aria-hidden", "true");
  meter.append(
    createThreatMeterHalf(teamZeroThreat, true),
    createThreatMeterHalf(teamOneThreat, false),
  );

  const accumulated = document.createElement("div");
  accumulated.className = "scoreboard-threat-accumulated";
  accumulated.append(
    createExpectedGoalsValue(teamZeroExpectedGoals, true),
    createExpectedGoalsLabel(),
    createExpectedGoalsValue(teamOneExpectedGoals, false),
  );

  readout.append(values, meter, accumulated);
  return readout;
}

function createThreatValue(value: number | null | undefined, isTeamZero: boolean): HTMLElement {
  const output = document.createElement("strong");
  output.className = `scoreboard-threat-value ${getTeamClass(isTeamZero)}`;
  output.textContent = formatThreatProbability(value);
  output.setAttribute(
    "aria-label",
    `${isTeamZero ? "Blue" : "Orange"} goal probability ${output.textContent}`,
  );
  return output;
}

function createThreatLabel(): HTMLElement {
  const label = document.createElement("span");
  label.className = "scoreboard-threat-label";
  label.textContent = "Goal in 5s";
  return label;
}

function createThreatMeterHalf(value: number | null | undefined, isTeamZero: boolean): HTMLElement {
  const half = document.createElement("span");
  half.className = `scoreboard-threat-meter-half ${getTeamClass(isTeamZero)}`;
  const fill = document.createElement("span");
  fill.className = "scoreboard-threat-meter-fill";
  fill.style.setProperty("--threat-value", `${normalizeThreatProbability(value) ?? 0}`);
  half.append(fill);
  return half;
}

function createExpectedGoalsLabel(): HTMLElement {
  const label = document.createElement("span");
  label.className = "scoreboard-threat-accumulated-label";
  label.textContent = "Expected goals";
  return label;
}

function createExpectedGoalsValue(
  value: number | null | undefined,
  isTeamZero: boolean,
): HTMLElement {
  const output = document.createElement("span");
  output.className = `scoreboard-threat-accumulated-value ${getTeamClass(isTeamZero)}`;
  output.textContent = formatExpectedGoals(value);
  return output;
}

export function formatExpectedGoals(value: number | null | undefined): string {
  return typeof value === "number" && Number.isFinite(value) ? value.toFixed(2) : "--";
}

function formatScoreboardInteger(value: number | null | undefined): string {
  return typeof value === "number" && Number.isFinite(value) ? `${Math.round(value)}` : "--";
}

function createScoreboardDivider(): HTMLElement {
  const divider = document.createElement("span");
  divider.className = "scoreboard-divider";
  divider.textContent = "-";
  return divider;
}

function createScoreboardGoalValue(
  goals: number | null | undefined,
  isTeamZero: boolean,
): HTMLElement {
  const score = document.createElement("strong");
  score.className = `scoreboard-goal-value ${getTeamClass(isTeamZero)}`;
  score.textContent = formatScoreboardInteger(goals);
  return score;
}

export function createScoreboardWindowController(
  options: ScoreboardWindowOptions,
): ScoreboardWindowController {
  return new ScoreboardWindowController(options);
}
