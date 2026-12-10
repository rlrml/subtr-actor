import * as THREE from "three";
import type {
  ReplayPlayerPlugin,
  ReplayPlayerPluginContext,
  ReplayPlayerRenderContext,
  ReplayPlayerPluginStateContext,
} from "./types";
import { boostAmountToPercent } from "./boost-units";
import { findFrameIndexAtTime } from "./replay-data";

/**
 * Default world-space lift (Unreal units) applied to each car before
 * projecting its floating name/boost label, so the pill sits above the car
 * instead of on it. Exposed so consumers can seed UI controls with the same
 * default the plugin uses.
 */
export const DEFAULT_FLOATING_NAMEPLATE_LIFT_UU = 250;

export interface BallchasingOverlayPluginOptions {
  showFloatingNames?: boolean;
  showFloatingBoostBars?: boolean;
  showTeamBoostHud?: boolean;
  showFollowedPlayerHud?: boolean;
  /**
   * How far (Unreal units) to lift the floating name/boost pills above each
   * car. A function is read every frame, so callers can wire it to a live UI
   * control. Defaults to {@link DEFAULT_FLOATING_NAMEPLATE_LIFT_UU}.
   */
  floatingLiftUu?: number | (() => number | null | undefined);
}

interface PlayerOverlayElements {
  floatingRoot: HTMLDivElement | null;
  floatingBoostFill: HTMLDivElement | null;
  floatingBoostText: HTMLSpanElement | null;
  teamHudEntry: HTMLDivElement | null;
  teamHudFill: HTMLDivElement | null;
  teamHudText: HTMLSpanElement | null;
  isAttached: boolean;
  lastPercent: number;
  lastInactive: boolean | null;
  lastFloatingHidden: boolean | null;
  lastTransform: string;
}

interface FollowedPlayerHudElements {
  root: HTMLDivElement;
  ring: HTMLDivElement;
  value: HTMLSpanElement;
  name: HTMLSpanElement;
  lastHidden: boolean;
  lastPercent: number;
  lastPlayerName: string;
  lastIsTeamZero: boolean | null;
}

const STYLE_ID = "subtr-actor-ballchasing-overlay-styles";
const TEAM_BLUE = "#3b82f6";
const TEAM_ORANGE = "#f59e0b";

function ensureStyles(): void {
  if (document.getElementById(STYLE_ID)) {
    return;
  }

  const style = document.createElement("style");
  style.id = STYLE_ID;
  style.textContent = `
    .sap-bc-overlay-root {
      position: absolute;
      inset: 0;
      z-index: 3;
      pointer-events: none;
      overflow: hidden;
      font-family: "IBM Plex Sans", "Segoe UI", Roboto, sans-serif;
    }

    .sap-bc-floating-layer {
      position: absolute;
      inset: 0;
      pointer-events: none;
    }

    .sap-bc-floating-track {
      position: absolute;
      display: flex;
      align-items: center;
      min-width: max-content;
      transform: translate(-50%, -100%);
      will-change: transform;
    }

    .sap-bc-player-selectable {
      pointer-events: auto;
      cursor: pointer;
    }

    .sap-bc-player-selectable:focus-visible {
      outline: 2px solid rgba(255, 255, 255, 0.88);
      outline-offset: 2px;
    }

    .sap-bc-floating-track[hidden] {
      display: none;
    }

    .sap-bc-floating-track.sap-bc-player-following {
      display: none;
    }

    .sap-bc-boost-bar {
      position: relative;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      min-width: 8rem;
      max-width: 14rem;
      min-height: 1.7rem;
      border-radius: 999px;
      overflow: hidden;
      border: 1px solid rgba(255, 255, 255, 0.42);
      background: rgba(6, 11, 17, 0.52);
      box-shadow: 0 10px 24px rgba(0, 0, 0, 0.24);
      backdrop-filter: blur(6px);
      transition:
        border-color 0.12s ease-out,
        box-shadow 0.12s ease-out,
        transform 0.12s ease-out;
    }

    .sap-bc-boost-bar-blue {
      background: rgba(18, 39, 68, 0.68);
      border-color: rgba(109, 169, 255, 0.5);
    }

    .sap-bc-boost-bar-orange {
      background: rgba(71, 35, 8, 0.72);
      border-color: rgba(255, 189, 110, 0.5);
    }

    .sap-bc-boost-fill {
      position: absolute;
      left: 0;
      top: 0;
      height: 100%;
      width: 0%;
      border-radius: 999px;
      transition: width 0.08s ease-out;
    }

    .sap-bc-boost-fill-blue {
      background:
        linear-gradient(90deg, rgba(123, 185, 255, 0.94), rgba(59, 130, 246, 0.96));
    }

    .sap-bc-boost-fill-orange {
      background:
        linear-gradient(90deg, rgba(255, 201, 118, 0.94), rgba(245, 158, 11, 0.96));
    }

    .sap-bc-boost-text {
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 0.35rem;
      position: relative;
      z-index: 1;
      min-width: 0;
      max-width: 100%;
      overflow: hidden;
      text-overflow: ellipsis;
      padding: 0.24rem 0.78rem;
      color: #ffffff;
      font-size: 0.82rem;
      font-weight: 800;
      text-shadow: 0 1px 3px rgba(0, 0, 0, 0.75);
      white-space: nowrap;
      font-variant-numeric: tabular-nums;
    }

    .sap-bc-team-hud {
      position: absolute;
      top: 0.7rem;
      display: flex;
      gap: 0.35rem;
      padding: 0.35rem 0.42rem;
      border-radius: 999px;
      background: rgba(9, 14, 21, 0.52);
      backdrop-filter: blur(8px);
      box-shadow: 0 14px 36px rgba(0, 0, 0, 0.2);
    }

    .sap-bc-team-hud-blue {
      right: calc(50% + 2.7rem);
      flex-direction: row;
      justify-content: flex-end;
      border-bottom: 2px solid ${TEAM_BLUE};
    }

    .sap-bc-team-hud-orange {
      left: calc(50% + 2.7rem);
      flex-direction: row;
      justify-content: flex-start;
      border-bottom: 2px solid ${TEAM_ORANGE};
    }

    .sap-bc-hud-player {
      display: flex;
      flex-direction: column;
      gap: 0.25rem;
    }

    .sap-bc-hud-boost-bar {
      position: relative;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      min-width: 5.9rem;
      max-width: 8rem;
      min-height: 1.05rem;
      border-radius: 999px;
      overflow: hidden;
      border: 1px solid rgba(255, 255, 255, 0.26);
      background: rgba(0, 0, 0, 0.44);
      transition:
        border-color 0.12s ease-out,
        box-shadow 0.12s ease-out,
        transform 0.12s ease-out;
    }

    .sap-bc-hud-boost-fill {
      position: absolute;
      left: 0;
      top: 0;
      height: 100%;
      width: 0%;
      border-radius: 999px;
      transition: width 0.08s ease-out;
    }

    .sap-bc-hud-boost-text {
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 0.35rem;
      position: relative;
      z-index: 1;
      min-width: 0;
      max-width: 100%;
      overflow: hidden;
      text-overflow: ellipsis;
      padding: 0.14rem 0.65rem;
      color: #ffffff;
      font-size: 0.64rem;
      font-weight: 700;
      text-shadow: 0 1px 2px rgba(0, 0, 0, 0.75);
      white-space: nowrap;
      font-variant-numeric: tabular-nums;
    }

    .sap-bc-hud-player-inactive {
      opacity: 0.45;
    }

    .sap-bc-player-selectable:hover .sap-bc-boost-bar,
    .sap-bc-player-selectable:hover .sap-bc-hud-boost-bar,
    .sap-bc-player-selectable:focus-visible .sap-bc-boost-bar,
    .sap-bc-player-selectable:focus-visible .sap-bc-hud-boost-bar {
      transform: translateY(-1px);
      border-color: rgba(255, 255, 255, 0.56);
      box-shadow: 0 10px 22px rgba(0, 0, 0, 0.24);
    }

    .sap-bc-player-following .sap-bc-boost-bar,
    .sap-bc-player-following .sap-bc-hud-boost-bar {
      border-color: rgba(255, 255, 255, 0.82);
      box-shadow:
        0 0 0 2px rgba(255, 255, 255, 0.22),
        0 12px 28px rgba(0, 0, 0, 0.28);
    }

    .sap-bc-followed-hud {
      position: absolute;
      right: 1rem;
      bottom: 5.2rem;
      display: flex;
      align-items: center;
      gap: 0.72rem;
      min-width: 8.8rem;
      padding: 0.58rem 0.7rem;
      border: 1px solid rgba(255, 255, 255, 0.2);
      border-radius: 0.55rem;
      background: rgba(6, 11, 17, 0.58);
      box-shadow: 0 14px 34px rgba(0, 0, 0, 0.28);
      backdrop-filter: blur(8px);
    }

    .sap-bc-followed-hud[hidden] {
      display: none;
    }

    .sap-bc-followed-hud-blue {
      border-color: rgba(109, 169, 255, 0.52);
    }

    .sap-bc-followed-hud-orange {
      border-color: rgba(255, 189, 110, 0.52);
    }

    .sap-bc-followed-boost-ring {
      --sap-bc-followed-boost: 0%;
      --sap-bc-followed-color: ${TEAM_BLUE};
      position: relative;
      display: grid;
      place-items: center;
      width: 4.1rem;
      height: 4.1rem;
      flex: 0 0 auto;
      border-radius: 50%;
      background:
        radial-gradient(circle at center, rgba(6, 11, 17, 0.95) 0 57%, transparent 58%),
        conic-gradient(
          var(--sap-bc-followed-color) var(--sap-bc-followed-boost),
          rgba(255, 255, 255, 0.16) 0
        );
      box-shadow:
        inset 0 0 0 1px rgba(255, 255, 255, 0.2),
        0 10px 22px rgba(0, 0, 0, 0.22);
    }

    .sap-bc-followed-hud-blue .sap-bc-followed-boost-ring {
      --sap-bc-followed-color: ${TEAM_BLUE};
    }

    .sap-bc-followed-hud-orange .sap-bc-followed-boost-ring {
      --sap-bc-followed-color: ${TEAM_ORANGE};
    }

    .sap-bc-followed-boost-value {
      color: #ffffff;
      font-size: 1.45rem;
      font-weight: 800;
      font-variant-numeric: tabular-nums;
      line-height: 1;
      text-shadow: 0 1px 3px rgba(0, 0, 0, 0.72);
    }

    .sap-bc-followed-meta {
      display: flex;
      flex-direction: column;
      min-width: 0;
      color: rgba(255, 255, 255, 0.82);
      font-size: 0.58rem;
      font-weight: 700;
      letter-spacing: 0.08em;
      line-height: 1.15;
      text-transform: uppercase;
    }

    .sap-bc-followed-name {
      display: block;
      max-width: 8rem;
      margin-top: 0.18rem;
      overflow: hidden;
      color: #ffffff;
      font-size: 0.78rem;
      font-weight: 800;
      letter-spacing: 0;
      text-overflow: ellipsis;
      text-transform: none;
      white-space: nowrap;
    }

    @media (max-width: 900px) {
      .sap-bc-team-hud {
        top: 3.25rem;
      }
    }

    @media (max-width: 640px) {
      .sap-bc-boost-bar {
        min-width: 6.7rem;
        max-width: 11rem;
        min-height: 1.2rem;
      }

      .sap-bc-boost-text {
        font-size: 0.64rem;
        padding-inline: 0.58rem;
      }

      /*
       * Team HUDs (a row of per-player boost bars on each side of center) are
       * too wide for a phone: with fixed-width bars a 3v3 roster runs off both
       * edges. Cap each HUD to its half of the viewport, anchor it tight to
       * center, and let the bars flex-shrink to share the space.
       */
      .sap-bc-team-hud {
        max-width: calc(50vw - 0.6rem);
        gap: 0.2rem;
        padding: 0.28rem 0.3rem;
      }

      .sap-bc-team-hud-blue {
        right: calc(50% + 0.3rem);
      }

      .sap-bc-team-hud-orange {
        left: calc(50% + 0.3rem);
      }

      .sap-bc-team-hud .sap-bc-hud-player {
        flex: 1 1 0;
        min-width: 0;
      }

      .sap-bc-hud-boost-bar {
        min-width: 0;
        max-width: none;
        width: 100%;
      }

      .sap-bc-hud-boost-text {
        gap: 0.2rem;
        padding-inline: 0.32rem;
        font-size: 0.58rem;
      }

      .sap-bc-followed-hud {
        right: 0.65rem;
        bottom: 4.85rem;
        min-width: 7.5rem;
        gap: 0.55rem;
        padding: 0.5rem 0.58rem;
      }

      .sap-bc-followed-boost-ring {
        width: 3.45rem;
        height: 3.45rem;
      }

      .sap-bc-followed-boost-value {
        font-size: 1.2rem;
      }

      .sap-bc-followed-name {
        max-width: 6.2rem;
        font-size: 0.68rem;
      }
    }
  `;
  document.head.append(style);
}

function lerpBoostAmount(context: ReplayPlayerRenderContext, playerIndex: number): number {
  const player = context.players[playerIndex];
  const currentAmount = player.frame?.boostAmount ?? 0;
  const nextAmount = player.nextFrame?.boostAmount ?? currentAmount;
  return THREE.MathUtils.lerp(currentAmount, nextAmount, context.alpha);
}

function replayBoostAmountAtTime(
  context: ReplayPlayerPluginStateContext,
  playerId: string,
): number | null {
  const track = context.replay.players.find((player) => player.id === playerId);
  if (!track) {
    return null;
  }

  const frameIndex = findFrameIndexAtTime(context.replay, context.state.currentTime);
  const nextFrameIndex = Math.min(frameIndex + 1, context.replay.frames.length - 1);
  const currentFrame = context.replay.frames[frameIndex];
  const nextFrame = context.replay.frames[nextFrameIndex] ?? currentFrame;
  const startTime = currentFrame?.time ?? context.state.currentTime;
  const endTime = nextFrame?.time ?? startTime;
  const alpha =
    endTime > startTime
      ? THREE.MathUtils.clamp((context.state.currentTime - startTime) / (endTime - startTime), 0, 1)
      : 0;
  const currentAmount = track.frames[frameIndex]?.boostAmount ?? 0;
  const nextAmount = track.frames[nextFrameIndex]?.boostAmount ?? currentAmount;
  return THREE.MathUtils.lerp(currentAmount, nextAmount, alpha);
}

function setBoostBarPercent(
  fill: HTMLElement | null,
  text: HTMLElement | null,
  percent: number,
  playerName: string,
): void {
  if (!fill || !text) {
    return;
  }

  fill.style.width = `${percent}%`;
  text.textContent = `${percent} ${playerName}`;
}

function setFollowedHud(
  elements: FollowedPlayerHudElements | null,
  amount: number,
  playerName: string,
  isTeamZero: boolean,
): void {
  if (!elements) {
    return;
  }

  const percent = Math.max(0, Math.min(100, Math.round(boostAmountToPercent(amount))));
  if (elements.lastHidden) {
    elements.root.hidden = false;
    elements.lastHidden = false;
  }
  if (elements.lastIsTeamZero !== isTeamZero) {
    elements.root.classList.toggle("sap-bc-followed-hud-blue", isTeamZero);
    elements.root.classList.toggle("sap-bc-followed-hud-orange", !isTeamZero);
    elements.lastIsTeamZero = isTeamZero;
  }
  if (elements.lastPercent !== percent || elements.lastPlayerName !== playerName) {
    elements.root.setAttribute("aria-label", `${playerName} boost ${percent}`);
  }
  if (elements.lastPercent !== percent) {
    elements.ring.style.setProperty("--sap-bc-followed-boost", `${percent}%`);
    elements.value.textContent = `${percent}`;
    elements.lastPercent = percent;
  }
  if (elements.lastPlayerName !== playerName) {
    elements.name.textContent = playerName;
    elements.lastPlayerName = playerName;
  }
}

function hideFollowedHud(elements: FollowedPlayerHudElements | null): void {
  if (!elements || elements.lastHidden) {
    return;
  }
  elements.root.hidden = true;
  elements.lastHidden = true;
}

function makePlayerSelectable(
  element: HTMLDivElement | null,
  context: ReplayPlayerPluginContext,
  playerId: string,
  playerName: string,
): void {
  if (!element) {
    return;
  }

  const followPlayer = (): void => {
    context.player.setAttachedPlayer(playerId);
  };

  element.classList.add("sap-bc-player-selectable");
  element.tabIndex = 0;
  element.setAttribute("role", "button");
  element.setAttribute("aria-label", `Follow ${playerName}`);
  element.title = `Follow ${playerName}`;
  element.addEventListener("click", followPlayer);
  element.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== " ") {
      return;
    }

    event.preventDefault();
    followPlayer();
  });
}

function projectToContainer(
  mesh: THREE.Object3D,
  worldOffset: THREE.Vector3,
  camera: THREE.Camera,
  width: number,
  height: number,
  out: THREE.Vector3,
): boolean {
  mesh.getWorldPosition(out);
  out.add(worldOffset);
  out.project(camera);

  if (out.z < -1 || out.z > 1) {
    return false;
  }

  out.x = ((out.x + 1) * width) / 2;
  out.y = ((1 - out.y) * height) / 2;

  if (out.x < -80 || out.x > width + 80 || out.y < -80 || out.y > height + 80) {
    return false;
  }

  return true;
}

export function createBallchasingOverlayPlugin(
  options: BallchasingOverlayPluginOptions = {},
): ReplayPlayerPlugin {
  const showFloatingNames = options.showFloatingNames ?? true;
  const showFloatingBoostBars = options.showFloatingBoostBars ?? true;
  const showTeamBoostHud = options.showTeamBoostHud ?? true;
  const showFollowedPlayerHud = options.showFollowedPlayerHud ?? true;

  let root: HTMLDivElement | null = null;
  let floatingLayer: HTMLDivElement | null = null;
  let blueHud: HTMLDivElement | null = null;
  let orangeHud: HTMLDivElement | null = null;
  let followedHud: FollowedPlayerHudElements | null = null;
  let changedContainerPosition = false;
  let originalContainerPosition = "";
  const playerElements = new Map<string, PlayerOverlayElements>();
  const floatingLiftSource = options.floatingLiftUu;
  const projected = new THREE.Vector3();
  // World-space lift applied to each car before projecting the floating label,
  // so the name/boost pill sits above the car instead of on it. Recomputed each
  // frame in beforeRender along the scene's up axis (read from the camera) — the
  // viewer renders Y-up while @rlrml/player's own scene is Z-up, so we never
  // hardcode an axis — and scaled by the (optionally live) configured lift.
  const floatingOffset = new THREE.Vector3();

  function resolveFloatingLiftUu(): number {
    const raw =
      typeof floatingLiftSource === "function" ? floatingLiftSource() : floatingLiftSource;
    return typeof raw === "number" && Number.isFinite(raw)
      ? raw
      : DEFAULT_FLOATING_NAMEPLATE_LIFT_UU;
  }

  function syncAttachedPlayer(attachedPlayerId: string | null): void {
    for (const [playerId, elements] of playerElements.entries()) {
      const isAttached = playerId === attachedPlayerId;
      elements.isAttached = isAttached;
      elements.floatingRoot?.classList.toggle("sap-bc-player-following", isAttached);
      elements.teamHudEntry?.classList.toggle("sap-bc-player-following", isAttached);
      elements.floatingRoot?.setAttribute("aria-pressed", isAttached ? "true" : "false");
      elements.teamHudEntry?.setAttribute("aria-pressed", isAttached ? "true" : "false");
    }
  }

  function syncFollowedHud(context: ReplayPlayerPluginStateContext): void {
    if (!followedHud || !context.state.attachedPlayerId) {
      hideFollowedHud(followedHud);
      return;
    }

    const track = context.replay.players.find(
      (player) => player.id === context.state.attachedPlayerId,
    );
    if (!track) {
      hideFollowedHud(followedHud);
      return;
    }

    const boostAmount = replayBoostAmountAtTime(context, track.id);
    if (boostAmount === null) {
      hideFollowedHud(followedHud);
      return;
    }

    setFollowedHud(followedHud, boostAmount, track.name, track.isTeamZero);
  }

  function buildHud(context: ReplayPlayerPluginContext, container: HTMLElement): void {
    ensureStyles();
    if (getComputedStyle(container).position === "static") {
      changedContainerPosition = true;
      originalContainerPosition = container.style.position;
      container.style.position = "relative";
    }

    root = document.createElement("div");
    root.className = "sap-bc-overlay-root";

    if (showFloatingNames || showFloatingBoostBars) {
      floatingLayer = document.createElement("div");
      floatingLayer.className = "sap-bc-floating-layer";
      root.append(floatingLayer);
    } else {
      floatingLayer = null;
    }

    if (showTeamBoostHud) {
      blueHud = document.createElement("div");
      blueHud.className = "sap-bc-team-hud sap-bc-team-hud-blue";
      orangeHud = document.createElement("div");
      orangeHud.className = "sap-bc-team-hud sap-bc-team-hud-orange";
      root.append(blueHud, orangeHud);
    } else {
      blueHud = null;
      orangeHud = null;
    }

    if (showFollowedPlayerHud) {
      const followedHudRoot = document.createElement("div");
      followedHudRoot.className = "sap-bc-followed-hud";
      followedHudRoot.hidden = true;

      const followedHudRing = document.createElement("div");
      followedHudRing.className = "sap-bc-followed-boost-ring";
      const followedHudValue = document.createElement("span");
      followedHudValue.className = "sap-bc-followed-boost-value";
      followedHudRing.append(followedHudValue);

      const followedHudMeta = document.createElement("div");
      followedHudMeta.className = "sap-bc-followed-meta";
      followedHudMeta.textContent = "Boost";
      const followedHudName = document.createElement("span");
      followedHudName.className = "sap-bc-followed-name";
      followedHudMeta.append(followedHudName);

      followedHudRoot.append(followedHudRing, followedHudMeta);
      root.append(followedHudRoot);
      followedHud = {
        root: followedHudRoot,
        ring: followedHudRing,
        value: followedHudValue,
        name: followedHudName,
        lastHidden: true,
        lastPercent: -1,
        lastPlayerName: "",
        lastIsTeamZero: null,
      };
    } else {
      followedHud = null;
    }

    for (const track of context.replay.players) {
      let floatingRoot: HTMLDivElement | null = null;
      let floatingBoostBar: HTMLDivElement | null = null;
      let floatingBoostFill: HTMLDivElement | null = null;
      let floatingBoostText: HTMLSpanElement | null = null;
      if (floatingLayer) {
        floatingRoot = document.createElement("div");
        floatingRoot.className = "sap-bc-floating-track";
        floatingRoot.hidden = true;

        if (showFloatingNames || showFloatingBoostBars) {
          floatingBoostBar = document.createElement("div");
          floatingBoostBar.className = `sap-bc-boost-bar ${
            track.isTeamZero ? "sap-bc-boost-bar-blue" : "sap-bc-boost-bar-orange"
          }`;
          floatingBoostFill = document.createElement("div");
          floatingBoostFill.className = `sap-bc-boost-fill ${
            track.isTeamZero ? "sap-bc-boost-fill-blue" : "sap-bc-boost-fill-orange"
          }`;
          floatingBoostText = document.createElement("span");
          floatingBoostText.className = "sap-bc-boost-text";
          floatingBoostBar.append(floatingBoostFill, floatingBoostText);
          floatingRoot.append(floatingBoostBar);
        }

        makePlayerSelectable(floatingRoot, context, track.id, track.name);
        floatingLayer.append(floatingRoot);
      }

      let teamHudEntry: HTMLDivElement | null = null;
      let teamHudFill: HTMLDivElement | null = null;
      let teamHudText: HTMLSpanElement | null = null;
      if (showTeamBoostHud) {
        teamHudEntry = document.createElement("div");
        teamHudEntry.className = "sap-bc-hud-player";

        const teamHudBar = document.createElement("div");
        teamHudBar.className = `sap-bc-hud-boost-bar ${
          track.isTeamZero ? "sap-bc-boost-bar-blue" : "sap-bc-boost-bar-orange"
        }`;
        teamHudFill = document.createElement("div");
        teamHudFill.className = `sap-bc-hud-boost-fill ${
          track.isTeamZero ? "sap-bc-boost-fill-blue" : "sap-bc-boost-fill-orange"
        }`;
        teamHudText = document.createElement("span");
        teamHudText.className = "sap-bc-hud-boost-text";
        teamHudBar.append(teamHudFill, teamHudText);
        teamHudEntry.append(teamHudBar);
        makePlayerSelectable(teamHudEntry, context, track.id, track.name);

        const hudContainer = track.isTeamZero ? blueHud : orangeHud;
        hudContainer?.append(teamHudEntry);
      }

      playerElements.set(track.id, {
        floatingRoot,
        floatingBoostFill,
        floatingBoostText,
        teamHudEntry,
        teamHudFill,
        teamHudText,
        isAttached: false,
        lastPercent: -1,
        lastInactive: null,
        lastFloatingHidden: true,
        lastTransform: "",
      });
    }

    container.append(root);
    syncAttachedPlayer(context.player.getState().attachedPlayerId);
    syncFollowedHud({ ...context, state: context.player.getState() });
  }

  return {
    id: "ballchasing-overlay",
    setup(context): void {
      buildHud(context, context.container);
    },
    onStateChange(context): void {
      syncAttachedPlayer(context.state.attachedPlayerId);
      syncFollowedHud(context);
    },
    teardown(context): void {
      root?.remove();
      root = null;
      floatingLayer = null;
      blueHud = null;
      orangeHud = null;
      followedHud = null;
      playerElements.clear();
      if (changedContainerPosition) {
        context.container.style.position = originalContainerPosition;
        changedContainerPosition = false;
      }
    },
    beforeRender(context): void {
      if (!root) {
        return;
      }

      // Read layout dimensions once BEFORE any DOM writes to prevent forced
      // synchronous layout reflows inside the per-player loop.
      const containerWidth = context.container.clientWidth || 1;
      const containerHeight = context.container.clientHeight || 1;

      // Recompute the lift each frame so a live UI control takes effect
      // immediately, and so the up axis tracks whichever scene we render in.
      floatingOffset
        .copy(context.scene.camera.up)
        .normalize()
        .multiplyScalar(resolveFloatingLiftUu() * (context.options.fieldScale ?? 1));

      let followedHudUpdated = false;
      const players = context.players;
      for (let playerIndex = 0; playerIndex < players.length; playerIndex += 1) {
        const player = players[playerIndex]!;
        const elements = playerElements.get(player.track.id);
        if (!elements) {
          continue;
        }

        const boostAmount = lerpBoostAmount(context, playerIndex);
        const isAttachedPlayer = elements.isAttached;
        if (isAttachedPlayer) {
          setFollowedHud(followedHud, boostAmount, player.track.name, player.track.isTeamZero);
          followedHudUpdated = true;
        }

        const percent = Math.max(0, Math.min(100, Math.round(boostAmountToPercent(boostAmount))));
        if (elements.lastPercent !== percent) {
          elements.lastPercent = percent;
          setBoostBarPercent(
            elements.floatingBoostFill,
            elements.floatingBoostText,
            percent,
            player.track.name,
          );
          setBoostBarPercent(
            elements.teamHudFill,
            elements.teamHudText,
            percent,
            player.track.name,
          );
        }

        const mesh = player.mesh;
        const active = mesh !== null && player.interpolatedPosition !== null;
        const inactive = !active;
        if (elements.lastInactive !== inactive) {
          elements.lastInactive = inactive;
          elements.teamHudEntry?.classList.toggle("sap-bc-hud-player-inactive", inactive);
        }

        if (!elements.floatingRoot) {
          continue;
        }

        if (
          isAttachedPlayer ||
          inactive ||
          !projectToContainer(
            mesh,
            floatingOffset,
            context.scene.camera,
            containerWidth,
            containerHeight,
            projected,
          )
        ) {
          if (elements.lastFloatingHidden !== true) {
            elements.lastFloatingHidden = true;
            elements.floatingRoot.hidden = true;
          }
          continue;
        }

        if (elements.lastFloatingHidden !== false) {
          elements.lastFloatingHidden = false;
          elements.floatingRoot.hidden = false;
        }
        const transform =
          `translate(${projected.x.toFixed(1)}px, ${projected.y.toFixed(1)}px) ` +
          "translate(-50%, -100%)";
        if (elements.lastTransform !== transform) {
          elements.lastTransform = transform;
          elements.floatingRoot.style.transform = transform;
        }
      }

      if (!followedHudUpdated) {
        hideFollowedHud(followedHud);
      }
    },
  };
}
