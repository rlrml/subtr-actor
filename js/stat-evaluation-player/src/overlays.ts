import * as THREE from "three";
import type { FrameRenderInfo, ReplayModel } from "@rlrml/player";

// Must match Rust DEFAULT_MOST_BACK_FORWARD_THRESHOLD_Y (approx two car lengths)
const MOST_BACK_FORWARD_THRESHOLD_Y = 236.0;

const FIELD_WALL_MARGIN = 24;
const FIELD_ZONE_BOUNDARY_Y = 2300.0;

/** Half-extents of the floor that field overlays cover. */
export interface FieldExtent {
  readonly halfX: number;
  readonly halfY: number;
}

export const STANDARD_FIELD_EXTENT: FieldExtent = { halfX: 4096 + FIELD_WALL_MARGIN, halfY: 5120 };

/** The floor extent of a replay's arena; standard Soccar when it has none. */
export function fieldExtentForReplay(replay: Pick<ReplayModel, "arena"> | null): FieldExtent {
  const arena = replay?.arena;
  if (!arena) {
    return STANDARD_FIELD_EXTENT;
  }
  return { halfX: arena.side_wall_x + FIELD_WALL_MARGIN, halfY: arena.back_wall_y };
}

const BAND_FILL_COLOR = 0xf6f6f3;
const BAND_FILL_OPACITY = 0.18;
const BAND_ARROW_COLOR = 0x111111;
const BLUE_TEAM_ACCENT_COLOR = 0x59c3ff;
const ORANGE_TEAM_ACCENT_COLOR = 0xffc15c;
const TEAM_STRIPE_OPACITY = 0.55;
const HALF_FIELD_BASE_OPACITY = 0.12;
const HALF_FIELD_ACTIVE_OPACITY = 0.28;

const BAND_BASE_Z = 3;
const STRIPE_Z = 4;
const ARROW_Z = 5;
const HALF_FIELD_Z = 2;
const ZONE_BOUNDARY_Z = 6;

const ZONE_BOUNDARY_COLOR = 0x0d1117;
const ZONE_BOUNDARY_OPACITY = 0.42;
const ZONE_BOUNDARY_THICKNESS = 18;
const ZONE_MIDLINE_OPACITY = 0.24;
const ZONE_MIDLINE_THICKNESS = 10;

const TEAM_LANE_EDGE_INSET_X = 220;
const TEAM_LANE_GAP_X = 200;
const TEAM_STRIPE_WIDTH = 140;
const MIN_ARROW_LENGTH = 220;
const ARROW_HEAD_LENGTH = 100;
const ARROW_HEAD_WIDTH = 120;

type BandKind = "back" | "forward" | "other";

export interface TeamLaneBounds {
  minX: number;
  maxX: number;
  centerX: number;
  width: number;
}

export interface RelativeBandDescriptor {
  kind: BandKind;
  centerY: number;
  halfDepth: number;
  directions: number[];
}

interface DirectionMarker {
  group: THREE.Group;
  shaftGeom: THREE.PlaneGeometry;
  shaftMesh: THREE.Mesh;
  headGeom: THREE.ShapeGeometry;
  headMesh: THREE.Mesh;
  material: THREE.MeshBasicMaterial;
  headLength: number;
}

interface ThresholdZone {
  group: THREE.Group;
  floorGeom: THREE.PlaneGeometry;
  floorMesh: THREE.Mesh;
  floorMaterial: THREE.MeshBasicMaterial;
  stripeGeom: THREE.PlaneGeometry;
  stripeMesh: THREE.Mesh;
  stripeMaterial: THREE.MeshBasicMaterial;
  primaryMarker: DirectionMarker;
  secondaryMarker: DirectionMarker;
}

interface HalfFieldSide {
  mesh: THREE.Mesh;
  material: THREE.MeshBasicMaterial;
}

export function getTeamLaneBounds(
  isTeamZero: boolean,
  extent: FieldExtent = STANDARD_FIELD_EXTENT,
): TeamLaneBounds {
  const innerEdge = TEAM_LANE_GAP_X / 2;
  if (isTeamZero) {
    const minX = -extent.halfX + TEAM_LANE_EDGE_INSET_X;
    const maxX = -innerEdge;
    return {
      minX,
      maxX,
      centerX: (minX + maxX) / 2,
      width: maxX - minX,
    };
  }

  const minX = innerEdge;
  const maxX = extent.halfX - TEAM_LANE_EDGE_INSET_X;
  return {
    minX,
    maxX,
    centerX: (minX + maxX) / 2,
    width: maxX - minX,
  };
}

export function computeTeamBandDescriptors(
  rawYs: number[],
  isTeamZero: boolean,
  threshold: number,
): RelativeBandDescriptor[] {
  if (rawYs.length < 2) return [];

  const rawMin = Math.min(...rawYs);
  const rawMax = Math.max(...rawYs);
  const spread = rawMax - rawMin;
  const backDirection = isTeamZero ? -1 : 1;
  const forwardDirection = -backDirection;

  if (spread <= threshold) {
    return [
      {
        kind: "other",
        centerY: (rawMin + rawMax) / 2,
        // Use the overlap of the back/front threshold bands for the collapsed other state.
        halfDepth: Math.max(threshold - spread / 2, threshold * 0.35),
        directions: [backDirection, forwardDirection],
      },
    ];
  }

  return [
    {
      kind: "back",
      centerY: isTeamZero ? rawMin : rawMax,
      halfDepth: threshold,
      directions: [backDirection],
    },
    {
      kind: "forward",
      centerY: isTeamZero ? rawMax : rawMin,
      halfDepth: threshold,
      directions: [forwardDirection],
    },
  ];
}

function createArrowHeadGeometry(width: number, length: number): THREE.ShapeGeometry {
  const shape = new THREE.Shape();
  shape.moveTo(0, length / 2);
  shape.lineTo(width / 2, -length / 2);
  shape.lineTo(-width / 2, -length / 2);
  shape.closePath();
  return new THREE.ShapeGeometry(shape);
}

function makeDirectionMarker(fieldScale: number): DirectionMarker {
  const headLength = ARROW_HEAD_LENGTH * fieldScale;
  const material = new THREE.MeshBasicMaterial({
    color: BAND_ARROW_COLOR,
    transparent: true,
    opacity: 0.9,
    side: THREE.DoubleSide,
    depthWrite: false,
    depthTest: false,
  });

  const group = new THREE.Group();
  group.visible = false;

  const shaftGeom = new THREE.PlaneGeometry(TEAM_STRIPE_WIDTH * 0.55 * fieldScale, 1);
  const shaftMesh = new THREE.Mesh(shaftGeom, material);
  shaftMesh.position.z = ARROW_Z;
  shaftMesh.renderOrder = 22;
  group.add(shaftMesh);

  const headGeom = createArrowHeadGeometry(ARROW_HEAD_WIDTH * fieldScale, headLength);
  const headMesh = new THREE.Mesh(headGeom, material);
  headMesh.position.z = ARROW_Z;
  headMesh.renderOrder = 23;
  group.add(headMesh);

  return {
    group,
    shaftGeom,
    shaftMesh,
    headGeom,
    headMesh,
    material,
    headLength,
  };
}

function setDirectionMarker(
  marker: DirectionMarker,
  centerX: number,
  totalLength: number,
  direction: number,
): void {
  const shaftLength = Math.max(totalLength - marker.headLength, marker.headLength * 0.2);

  marker.group.position.x = centerX;
  marker.group.rotation.z = direction > 0 ? 0 : Math.PI;

  marker.shaftMesh.scale.y = shaftLength;
  marker.shaftMesh.position.y = -marker.headLength / 2;
  marker.headMesh.position.y = totalLength / 2 - marker.headLength / 2;
  marker.group.visible = true;
}

function hideDirectionMarker(marker: DirectionMarker): void {
  marker.group.visible = false;
}

function makeThresholdZone(fieldScale: number, stripeColor: number): ThresholdZone {
  const group = new THREE.Group();
  group.visible = false;

  const floorMaterial = new THREE.MeshBasicMaterial({
    color: BAND_FILL_COLOR,
    transparent: true,
    opacity: BAND_FILL_OPACITY,
    side: THREE.DoubleSide,
    depthWrite: false,
    depthTest: false,
  });

  const floorGeom = new THREE.PlaneGeometry(1, 1);
  const floorMesh = new THREE.Mesh(floorGeom, floorMaterial);
  floorMesh.position.z = BAND_BASE_Z;
  floorMesh.renderOrder = 20;
  group.add(floorMesh);

  const stripeMaterial = new THREE.MeshBasicMaterial({
    color: stripeColor,
    transparent: true,
    opacity: TEAM_STRIPE_OPACITY,
    side: THREE.DoubleSide,
    depthWrite: false,
    depthTest: false,
  });

  const stripeGeom = new THREE.PlaneGeometry(1, 1);
  const stripeMesh = new THREE.Mesh(stripeGeom, stripeMaterial);
  stripeMesh.position.z = STRIPE_Z;
  stripeMesh.renderOrder = 21;
  group.add(stripeMesh);

  const primaryMarker = makeDirectionMarker(fieldScale);
  const secondaryMarker = makeDirectionMarker(fieldScale);
  group.add(primaryMarker.group);
  group.add(secondaryMarker.group);

  return {
    group,
    floorGeom,
    floorMesh,
    floorMaterial,
    stripeGeom,
    stripeMesh,
    stripeMaterial,
    primaryMarker,
    secondaryMarker,
  };
}

function hideZone(zone: ThresholdZone): void {
  zone.group.visible = false;
  hideDirectionMarker(zone.primaryMarker);
  hideDirectionMarker(zone.secondaryMarker);
}

function updateZone(
  zone: ThresholdZone,
  descriptor: RelativeBandDescriptor,
  lane: TeamLaneBounds,
  fieldScale: number,
  extent: FieldExtent,
): void {
  const depth = descriptor.halfDepth * 2 * fieldScale;
  const fieldWidth = extent.halfX * 2 * fieldScale;
  const laneWidth = lane.width * fieldScale;
  const laneCenterX = lane.centerX * fieldScale;
  const stripeWidth = TEAM_STRIPE_WIDTH * fieldScale;
  const maxArrowLength = Math.max(depth - 32 * fieldScale, zone.primaryMarker.headLength * 1.15);
  const arrowLength = Math.min(
    maxArrowLength,
    Math.max(MIN_ARROW_LENGTH * fieldScale, depth * 0.6),
  );

  zone.group.position.y = descriptor.centerY * fieldScale;

  zone.floorMesh.position.x = 0;
  zone.floorMesh.scale.set(fieldWidth, depth, 1);

  zone.stripeMesh.position.x = laneCenterX;
  zone.stripeMesh.scale.set(stripeWidth, depth, 1);

  hideDirectionMarker(zone.primaryMarker);
  hideDirectionMarker(zone.secondaryMarker);

  if (descriptor.directions.length === 1) {
    setDirectionMarker(zone.primaryMarker, laneCenterX, arrowLength, descriptor.directions[0]!);
  } else {
    const arrowOffsetX = laneWidth * 0.18;
    setDirectionMarker(
      zone.primaryMarker,
      laneCenterX - arrowOffsetX,
      arrowLength,
      descriptor.directions[0]!,
    );
    setDirectionMarker(
      zone.secondaryMarker,
      laneCenterX + arrowOffsetX,
      arrowLength,
      descriptor.directions[1]!,
    );
  }

  zone.group.visible = true;
}

function disposeDirectionMarker(marker: DirectionMarker): void {
  marker.group.removeFromParent();
  marker.shaftGeom.dispose();
  marker.headGeom.dispose();
  marker.material.dispose();
}

export class ThresholdZoneOverlay {
  private extent: FieldExtent;
  private blueBack: ThresholdZone;
  private blueForward: ThresholdZone;
  private blueOther: ThresholdZone;
  private orangeBack: ThresholdZone;
  private orangeForward: ThresholdZone;
  private orangeOther: ThresholdZone;
  private readonly blueZones: Map<BandKind, ThresholdZone>;
  private readonly orangeZones: Map<BandKind, ThresholdZone>;
  private readonly allZones: ThresholdZone[];
  private readonly blueLane: TeamLaneBounds;
  private readonly orangeLane: TeamLaneBounds;
  private readonly bluePlayers: ReplayModel["players"];
  private readonly orangePlayers: ReplayModel["players"];
  private readonly rawYsScratch: number[] = [];

  constructor(parent: THREE.Object3D, replay: ReplayModel, fieldScale: number) {
    this.extent = fieldExtentForReplay(replay);
    this.blueBack = makeThresholdZone(fieldScale, BLUE_TEAM_ACCENT_COLOR);
    this.blueForward = makeThresholdZone(fieldScale, BLUE_TEAM_ACCENT_COLOR);
    this.blueOther = makeThresholdZone(fieldScale, BLUE_TEAM_ACCENT_COLOR);
    this.orangeBack = makeThresholdZone(fieldScale, ORANGE_TEAM_ACCENT_COLOR);
    this.orangeForward = makeThresholdZone(fieldScale, ORANGE_TEAM_ACCENT_COLOR);
    this.orangeOther = makeThresholdZone(fieldScale, ORANGE_TEAM_ACCENT_COLOR);
    this.blueZones = new Map<BandKind, ThresholdZone>([
      ["back", this.blueBack],
      ["forward", this.blueForward],
      ["other", this.blueOther],
    ]);
    this.orangeZones = new Map<BandKind, ThresholdZone>([
      ["back", this.orangeBack],
      ["forward", this.orangeForward],
      ["other", this.orangeOther],
    ]);
    this.allZones = [
      this.blueBack,
      this.blueForward,
      this.blueOther,
      this.orangeBack,
      this.orangeForward,
      this.orangeOther,
    ];
    this.blueLane = getTeamLaneBounds(true, this.extent);
    this.orangeLane = getTeamLaneBounds(false, this.extent);
    this.bluePlayers = replay.players.filter((player) => player.isTeamZero);
    this.orangePlayers = replay.players.filter((player) => !player.isTeamZero);

    for (const zone of this.allZones) {
      parent.add(zone.group);
    }
  }

  update(info: FrameRenderInfo, fieldScale: number): void {
    const { frameIndex } = info;
    this.updateTeam(true, this.bluePlayers, this.blueLane, this.blueZones, frameIndex, fieldScale);
    this.updateTeam(
      false,
      this.orangePlayers,
      this.orangeLane,
      this.orangeZones,
      frameIndex,
      fieldScale,
    );
  }

  private updateTeam(
    isTeamZero: boolean,
    teamPlayers: ReplayModel["players"],
    lane: TeamLaneBounds,
    teamZones: Map<BandKind, ThresholdZone>,
    frameIndex: number,
    fieldScale: number,
  ): void {
    const rawYs = this.rawYsScratch;
    rawYs.length = 0;

    for (let index = 0; index < teamPlayers.length; index += 1) {
      const frame = teamPlayers[index]!.frames[frameIndex];
      if (!frame?.position) continue;
      rawYs.push(frame.position.y);
    }

    for (const zone of teamZones.values()) {
      hideZone(zone);
    }

    if (teamPlayers.length < 2 || rawYs.length !== teamPlayers.length) {
      return;
    }

    const descriptors = computeTeamBandDescriptors(
      rawYs,
      isTeamZero,
      MOST_BACK_FORWARD_THRESHOLD_Y,
    );
    for (let index = 0; index < descriptors.length; index += 1) {
      const descriptor = descriptors[index]!;
      const zone = teamZones.get(descriptor.kind);
      if (!zone) continue;
      updateZone(zone, descriptor, lane, fieldScale, this.extent);
    }
  }

  dispose(): void {
    for (const zone of this.allZones) {
      zone.group.removeFromParent();
      zone.floorGeom.dispose();
      zone.floorMaterial.dispose();
      zone.stripeGeom.dispose();
      zone.stripeMaterial.dispose();
      disposeDirectionMarker(zone.primaryMarker);
      disposeDirectionMarker(zone.secondaryMarker);
    }
  }
}

export function getBallSideFromY(
  ballY: number | null | undefined,
): "team-zero" | "team-one" | null {
  if (ballY === null || ballY === undefined || Number.isNaN(ballY)) {
    return null;
  }

  return ballY < 0 ? "team-zero" : "team-one";
}

export class HalfFieldOverlay {
  private group: THREE.Group;
  private teamZeroSide: HalfFieldSide;
  private teamOneSide: HalfFieldSide;
  private lastBallSide: "team-zero" | "team-one" | null | undefined = undefined;

  constructor(
    parent: THREE.Object3D,
    fieldScale: number,
    extent: FieldExtent = STANDARD_FIELD_EXTENT,
  ) {
    this.group = new THREE.Group();
    this.teamZeroSide = this.createHalfFieldSide(BLUE_TEAM_ACCENT_COLOR);
    this.teamOneSide = this.createHalfFieldSide(ORANGE_TEAM_ACCENT_COLOR);

    const halfWidth = extent.halfX * fieldScale;
    const halfDepth = extent.halfY * fieldScale;

    this.teamZeroSide.mesh.position.set(0, -halfDepth / 2, HALF_FIELD_Z);
    this.teamZeroSide.mesh.scale.set(halfWidth * 2, halfDepth, 1);
    this.teamOneSide.mesh.position.set(0, halfDepth / 2, HALF_FIELD_Z);
    this.teamOneSide.mesh.scale.set(halfWidth * 2, halfDepth, 1);

    this.group.add(this.teamZeroSide.mesh);
    this.group.add(this.teamOneSide.mesh);
    parent.add(this.group);
  }

  update(ballY: number | null | undefined): void {
    const ballSide = getBallSideFromY(ballY);
    if (this.lastBallSide === ballSide) {
      return;
    }
    this.lastBallSide = ballSide;
    this.teamZeroSide.material.opacity =
      ballSide === "team-zero" ? HALF_FIELD_ACTIVE_OPACITY : HALF_FIELD_BASE_OPACITY;
    this.teamOneSide.material.opacity =
      ballSide === "team-one" ? HALF_FIELD_ACTIVE_OPACITY : HALF_FIELD_BASE_OPACITY;
  }

  dispose(): void {
    this.group.removeFromParent();
    this.teamZeroSide.mesh.geometry.dispose();
    this.teamZeroSide.material.dispose();
    this.teamOneSide.mesh.geometry.dispose();
    this.teamOneSide.material.dispose();
  }

  private createHalfFieldSide(color: number): HalfFieldSide {
    const geometry = new THREE.PlaneGeometry(1, 1);
    const material = new THREE.MeshBasicMaterial({
      color,
      transparent: true,
      opacity: HALF_FIELD_BASE_OPACITY,
      side: THREE.DoubleSide,
      depthWrite: false,
      depthTest: false,
    });
    const mesh = new THREE.Mesh(geometry, material);
    mesh.renderOrder = 18;
    return { mesh, material };
  }
}

export function createZoneBoundaryLines(
  parent: THREE.Object3D,
  fieldScale: number,
  extent: FieldExtent = STANDARD_FIELD_EXTENT,
): THREE.Group {
  const group = new THREE.Group();
  const fieldWidth = extent.halfX * 2 * fieldScale;

  const makeStrip = (y: number, thickness: number, opacity: number): THREE.Mesh => {
    const geometry = new THREE.PlaneGeometry(fieldWidth, thickness * fieldScale);
    const material = new THREE.MeshBasicMaterial({
      color: ZONE_BOUNDARY_COLOR,
      transparent: true,
      opacity,
      side: THREE.DoubleSide,
      depthWrite: false,
      depthTest: false,
    });
    const mesh = new THREE.Mesh(geometry, material);
    mesh.position.set(0, y, ZONE_BOUNDARY_Z);
    mesh.renderOrder = 24;
    return mesh;
  };

  for (const ySign of [-1, 1]) {
    const y = ySign * FIELD_ZONE_BOUNDARY_Y * fieldScale;
    group.add(makeStrip(y, ZONE_BOUNDARY_THICKNESS, ZONE_BOUNDARY_OPACITY));
  }

  group.add(makeStrip(0, ZONE_MIDLINE_THICKNESS, ZONE_MIDLINE_OPACITY));

  parent.add(group);
  return group;
}
