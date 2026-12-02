import test from "node:test";
import assert from "node:assert/strict";
import * as THREE from "three";

import { createBoostPadOverlayPlugin } from "../src/boost-pad-overlay";
import type { ReplayBoostPad, ReplayPlayerPluginContext } from "../src/types";

test("boost pad overlay plugin disposes all pad geometries and materials on teardown", () => {
  const replayRoot = new THREE.Group();
  const scene = new THREE.Scene();
  scene.environment = new THREE.Texture();

  const boostPads: ReplayBoostPad[] = [
    {
      index: 0,
      padId: "big-0",
      size: "big",
      position: { x: -3072, y: -4096, z: 73 },
      events: [],
    },
    {
      index: 1,
      padId: "small-0",
      size: "small",
      position: { x: 0, y: -2816, z: 70 },
      events: [],
    },
  ];

  const plugin = createBoostPadOverlayPlugin();
  const context = {
    replay: { boostPads },
    scene: {
      scene,
      replayRoot,
      renderer: {} as THREE.WebGLRenderer,
    },
    player: {
      getState: () => ({ currentTime: 0 }),
    },
  } as unknown as ReplayPlayerPluginContext;

  plugin.setup!(context);

  const geometries: THREE.BufferGeometry[] = [];
  const materials: THREE.Material[] = [];
  const disposedGeometries = new Set<THREE.BufferGeometry>();
  const disposedMaterials = new Set<THREE.Material>();

  replayRoot.traverse((child) => {
    const mesh = child as THREE.Mesh;
    if (!mesh.isMesh) return;
    if (mesh.geometry) {
      geometries.push(mesh.geometry);
      const originalDispose = mesh.geometry.dispose.bind(mesh.geometry);
      mesh.geometry.dispose = () => {
        disposedGeometries.add(mesh.geometry);
        originalDispose();
      };
    }
    const meshMaterials = Array.isArray(mesh.material) ? mesh.material : [mesh.material];
    for (const material of meshMaterials) {
      materials.push(material);
      const originalDispose = material.dispose.bind(material);
      material.dispose = () => {
        disposedMaterials.add(material);
        originalDispose();
      };
    }
  });

  assert.ok(geometries.length > 0, "expected boost pad meshes with geometries");
  assert.ok(materials.length > 0, "expected boost pad meshes with materials");

  plugin.teardown!();

  assert.equal(replayRoot.children.length, 0, "pad root should be detached from replayRoot");
  assert.equal(disposedGeometries.size, new Set(geometries).size);
  assert.equal(disposedMaterials.size, new Set(materials).size);
  scene.environment.dispose();
});
