import test from "node:test";
import assert from "node:assert/strict";
import * as THREE from "three";

import { createCameraPlugin } from "../src/player/plugins/camera";
import type { PlayerPluginContext, PlayerRenderContext } from "../src/player/types";

function makeFakeDomElement(): HTMLCanvasElement {
  return {
    addEventListener() {},
    removeEventListener() {},
    setAttribute() {},
    removeAttribute() {},
    requestPointerLock() {},
    ownerDocument: globalThis.document,
    style: {},
    clientWidth: 1280,
    clientHeight: 720,
    getBoundingClientRect: () => ({
      left: 0,
      top: 0,
      width: 1280,
      height: 720,
    }),
  } as unknown as HTMLCanvasElement;
}

test("camera plugin does not overwrite camera FOV while in orbit mode", () => {
  const originalDomRect = globalThis.DOMRect;
  const originalWindow = globalThis.window;
  const originalDocument = globalThis.document;
  if (typeof globalThis.DOMRect === "undefined") {
    Object.defineProperty(globalThis, "DOMRect", {
      configurable: true,
      value: class FakeDOMRect {
        constructor(
          public x = 0,
          public y = 0,
          public width = 0,
          public height = 0,
        ) {}
      },
    });
  }
  if (typeof globalThis.window === "undefined") {
    Object.defineProperty(globalThis, "window", {
      configurable: true,
      value: {
        addEventListener() {},
        removeEventListener() {},
      },
    });
  }
  if (typeof globalThis.document === "undefined") {
    Object.defineProperty(globalThis, "document", {
      configurable: true,
      value: {
        addEventListener() {},
        removeEventListener() {},
        pointerLockElement: null,
        exitPointerLock() {},
      },
    });
  }

  try {
    const camera = new THREE.PerspectiveCamera(42, 16 / 9, 1, 10000);
    const plugin = createCameraPlugin({ mode: "orbit", settings: { fov: 110 } });
    const domElement = makeFakeDomElement();

    const pluginCtx = {
      camera,
      renderer: { domElement },
      player: {
        controls: { enabled: true, target: new THREE.Vector3() },
        adapter: { getPlayer: () => undefined },
        actorManager: { ballActorId: null, actors: {} },
      },
    } as unknown as PlayerPluginContext;

    const renderCtx = {
      camera,
      ball: { object3d: null },
      cars: [],
      player: pluginCtx.player,
    } as unknown as PlayerRenderContext;

    plugin.setup!(pluginCtx);
    assert.equal(plugin.getMode(), "orbit");

    // Simulate a free-camera preset transition setting a non-RL vertical FOV.
    camera.fov = 38;
    plugin.beforeRender!(renderCtx);
    assert.equal(camera.fov, 38, "orbit mode must leave camera.fov untouched");

    // Switching to a managed mode ("free") applies the horizontal-to-vertical FOV.
    plugin.setMode("free");
    plugin.beforeRender!(renderCtx);
    assert.notEqual(camera.fov, 38, "managed camera mode should apply RL FOV");
    assert.ok(
      camera.fov > 70 && camera.fov < 85,
      `expected ~78 deg vertical FOV, got ${camera.fov}`,
    );

    plugin.teardown!();
  } finally {
    Object.defineProperty(globalThis, "DOMRect", {
      configurable: true,
      value: originalDomRect,
    });
    Object.defineProperty(globalThis, "window", {
      configurable: true,
      value: originalWindow,
    });
    Object.defineProperty(globalThis, "document", {
      configurable: true,
      value: originalDocument,
    });
  }
});
