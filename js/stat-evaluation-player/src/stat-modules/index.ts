import {
  createFiftyFiftyModule,
  createPossessionModule,
  createBallHalfModule,
  createBallThirdModule,
  createRushModule,
} from "./teamModules.ts";
import {
  createBackboardModule,
  createAirDribbleModule,
  createBallCarryModule,
  createBoostModule,
  createBumpModule,
  createCeilingShotModule,
  createCoreModule,
  createDemoModule,
  createDodgeModule,
  createDodgeResetModule,
  createDoubleTapModule,
  createFlickModule,
  createFlipResetModule,
  createHalfFlipModule,
  createMovementModule,
  createOneTimerModule,
  createPassModule,
  createPinchModule,
  createPowerslideModule,
  createRotationModule,
  createSpeedFlipModule,
  createTouchModule,
  createWavedashModule,
  createWallAerialModule,
  createWallAerialShotModule,
  createWhiffModule,
} from "./playerModules.ts";
import {
  createAbsolutePositioningModule,
  createRelativePositioningModule,
} from "./positioningModules.ts";
import type { BoostPickupFilterController } from "../boostPickupFilters.ts";
import { createExpectedGoalsModule } from "./expectedGoalsModule.ts";

export { hasBoostPickupAnimationTimelineMatch } from "../boostPickupFilters.ts";
export {
  DEPTH_ROLE_LABELS,
  getCurrentDepthRole,
  getCurrentRole,
  getStatsPlayerSnapshot,
  getTeamClass,
  RELATIVE_POSITIONING_MODULE_ID,
  ROLE_LABELS,
} from "./types.ts";
export type { DepthRole, Role, StatModule, StatModuleContext, StatModuleRuntime } from "./types.ts";

export function createStatModules(
  runtime: import("./types.ts").StatModuleRuntime,
  options: { boostPickupFilters?: BoostPickupFilterController } = {},
) {
  return [
    createCoreModule(),
    createBackboardModule(),
    createCeilingShotModule(),
    createWallAerialModule(),
    createWallAerialShotModule(),
    createDoubleTapModule(),
    createOneTimerModule(),
    createPinchModule(),
    createPassModule(),
    createPossessionModule(runtime),
    createFiftyFiftyModule(),
    createBallHalfModule(),
    createBallThirdModule(),
    createRushModule(),
    createExpectedGoalsModule(),
    createRelativePositioningModule(),
    createAbsolutePositioningModule(),
    createRotationModule(),
    createDodgeModule(),
    createSpeedFlipModule(),
    createHalfFlipModule(),
    createWavedashModule(),
    createTouchModule(runtime),
    createWhiffModule(),
    createFlickModule(),
    createDodgeResetModule(),
    createFlipResetModule(),
    createAirDribbleModule(),
    createBoostModule(runtime, options.boostPickupFilters),
    createBallCarryModule(),
    createMovementModule(runtime),
    createPowerslideModule(),
    createDemoModule(),
    createBumpModule(),
  ];
}
