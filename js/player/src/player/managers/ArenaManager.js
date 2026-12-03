import * as THREE from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { DRACOLoader } from "three/examples/jsm/loaders/DRACOLoader.js";
import { OBJLoader } from "three/examples/jsm/loaders/OBJLoader.js";
import { resolvePlayerAssetUrl } from "../asset-url.js";
import { buildProceduralArena } from "../arena/procedural-arena";
import { isStandardSoccarArena, STANDARD_SOCCAR_ARENA } from "../../replay-arena";

const stadiumTemplatePromises = new Map();

async function loadStadiumTemplate(gltfLoader, assetBase) {
  const url = resolvePlayerAssetUrl("models/stadium/stadium.glb", assetBase);
  let templatePromise = stadiumTemplatePromises.get(url);
  if (!templatePromise) {
    templatePromise = gltfLoader
      .loadAsync(url)
      .then((gltf) => {
        const arena = gltf.scene;
        prepareArenaTemplate(arena);
        return arena;
      })
      .catch((error) => {
        stadiumTemplatePromises.delete(url);
        throw error;
      });
    stadiumTemplatePromises.set(url, templatePromise);
  }
  return templatePromise;
}

function prepareArenaTemplate(arena) {
  // Materials that need visibility fix (disappear at certain camera angles)
  const visibilityFixMaterials = [
    "Sol_Trait_T0",
    "Sol_Trait_T1",
    "Milieu_Forme",
    "Milieu_Forme.001",
    "cage_T0",
    "cage_T1",
    "Couleur_Hexagone_T0",
    "Couleur_Hexagone_T1",
    "wall_gradient_color_2",
    "wall_gradient_color_2.001",
    "Fond_BackBoard_Transparent", // For Transparant_BackBoard_+_Cage meshes
    "dégradé_transparent_T0",
    "dégradé_transparent_T1", // Glow effects on field edges
    "grid_transperant", // Goal glass mesh
    "Detail_Milieu",
    "Detail_Milieu.001", // Field mid details
  ];

  // Mesh name patterns that need frustum culling disabled (glow effects with incorrect bounding box)
  const disableFrustumCullingPatterns = ["Glow", "Glass"];

  // Meshes that should NOT cast shadows (ceilings, transparent elements)
  const noCastShadowMeshes = ["Plafond_Hexagone_T0", "Plafond_Hexagone_T1", "Plafond_Transparent"];

  arena.traverse((child) => {
    if (!child.isMesh) {
      return;
    }

    child.receiveShadow = true;
    // Disable castShadow for ceiling meshes
    child.castShadow = !noCastShadowMeshes.includes(child.name);

    // Disable frustum culling for glow meshes (they have incorrect bounding boxes)
    const shouldDisableFrustumCulling = disableFrustumCullingPatterns.some((pattern) =>
      child.name.includes(pattern),
    );
    if (shouldDisableFrustumCulling) {
      console.log(`[ArenaManager] Disabling frustum culling for: ${child.name}`);
      child.frustumCulled = false;
    }

    // Hexagon patterns render far louder here than the game's subtle originals.
    if (child.material && /^Hexagone_T[01]$/.test(child.material.name ?? "")) {
      child.material = child.material.clone();
      child.material.transparent = true;
      child.material.opacity = 0.18;
      child.material.depthWrite = false;
      child.renderOrder = 1;
    }

    // Field advert strip carries a baked ballcam.tv ad texture; hide the ad face.
    if (child.material && child.material.name === "bannière_pub") {
      child.visible = false;
    }

    // Floor hex overlay + OOB honeycomb apron.
    if (child.material && child.material.name === "Sol_Hexagone") {
      child.material = child.material.clone();
      child.material.color.setScalar(0.35);
      child.material.metalness = 0;
      child.material.roughness = 1;
    }

    // Fix visibility issues (disappearing at certain angles)
    if (
      child.material &&
      child.material.name &&
      visibilityFixMaterials.includes(child.material.name)
    ) {
      console.log(
        `[ArenaManager] Fixing visibility for: ${child.name} (material: ${child.material.name})`,
      );
      child.material = child.material.clone();
      child.material.side = THREE.DoubleSide; // Render both sides
      child.material.depthWrite = false; // Don't write to depth buffer
      child.renderOrder = 1; // Render after floor
      child.frustumCulled = false; // Also disable frustum culling for these
    }
  });
}

export class ArenaManager {
  constructor(scene, options = {}) {
    this.scene = scene;
    this.assetBase = options.assetBase;
    this.arenaMeshes = []; // Store references to arena meshes for raycasting
    this.stadium = null; // Standard Soccar stadium model, once loaded
    this.stadiumMeshes = [];
    this.stadiumLoad = null;
    this.proceduralArena = null; // Drawn arena for maps the stadium model does not fit
    this.arena = STANDARD_SOCCAR_ARENA;
    this.arenaGeneration = 0;
    this.drawingCollider = null; // Simplified mesh for drawing raycasting
    this.drawingColliderMeshes = []; // Individual meshes from the collider
    this.arenaDecorMesh = null; // Arena decoration mesh (stands, surroundings)
    this.showArenaDecor = true; // Whether to show arena decoration

    // Setup DRACO loader for compressed meshes
    this.dracoLoader = new DRACOLoader();
    this.dracoLoader.setDecoderPath(resolvePlayerAssetUrl("draco/", this.assetBase));

    // Setup GLTF loader with DRACO support
    this.gltfLoader = new GLTFLoader();
    this.gltfLoader.setDRACOLoader(this.dracoLoader);
  }

  /**
   * Show the arena a replay was played in: the stadium model for standard
   * Soccar, a drawn arena for any other shape, and an open grid for `null`
   * (an arena with no described shape).
   * @param {import("../../replay-arena").ReplayArena | null} arena
   * @param {number} groundZ - Height of the open grid when there is no arena
   * @param {import("../../replay-dropshot").ReplayDropshotFloor | null} dropshotFloor
   */
  async setArena(arena, groundZ = 0, dropshotFloor = null) {
    const generation = ++this.arenaGeneration;
    this.arena = arena;
    const standard = isStandardSoccarArena(arena);

    if (this.proceduralArena) {
      this.scene.remove(this.proceduralArena.group);
      this.proceduralArena.dispose();
      this.proceduralArena = null;
    }
    if (!standard) {
      this.proceduralArena = buildProceduralArena(arena, groundZ, dropshotFloor);
      this.scene.add(this.proceduralArena.group);
    }
    this.syncArenaVisibility();

    if (standard) {
      await this.loadArenaMeshes();
      if (generation === this.arenaGeneration) {
        this.syncArenaVisibility();
      }
    }
  }

  /** Brings the parts of the arena that change during a replay to a time. */
  update(time) {
    this.proceduralArena?.update?.(time);
  }

  syncArenaVisibility() {
    const standard = isStandardSoccarArena(this.arena);
    if (this.stadium) {
      this.stadium.visible = standard;
    }
    if (this.arenaDecorMesh) {
      this.arenaDecorMesh.visible = standard && this.showArenaDecor;
    }
    if (this.drawingCollider) {
      this.drawingCollider.visible = standard;
    }
    this.arenaMeshes = standard ? this.stadiumMeshes : (this.proceduralArena?.raycastMeshes ?? []);
  }

  loadArenaMeshes() {
    this.stadiumLoad ??= this.loadStadium();
    return this.stadiumLoad;
  }

  async loadStadium() {
    try {
      console.log("Loading arena mesh...");

      const template = await loadStadiumTemplate(this.gltfLoader, this.assetBase);
      const arena = template.clone(true);

      // Collect instance meshes for raycasting. The immutable decoded template
      // is shared across player instances with the same asset root, so event
      // review can switch replays without reparsing the stadium GLB every time.
      arena.traverse((child) => {
        if (child.isMesh) {
          this.stadiumMeshes.push(child);
        }
      });

      this.stadium = arena;
      this.scene.add(arena);
    } catch (error) {
      console.error("Error loading arena mesh:", error);
      // Fallback: add a simple floor if arena loading fails
      const planeGeometry = new THREE.PlaneGeometry(10240, 8192);
      const planeMaterial = new THREE.MeshStandardMaterial({
        color: 0x333333,
        side: THREE.DoubleSide,
      });
      const plane = new THREE.Mesh(planeGeometry, planeMaterial);
      plane.rotation.x = -Math.PI / 2;
      plane.receiveShadow = true;
      this.stadium = plane;
      this.scene.add(plane);
      this.stadiumMeshes.push(plane);
    }
    this.syncArenaVisibility();
  }

  /**
   * Get all arena meshes for raycasting
   * @returns {THREE.Mesh[]}
   */
  getArenaMeshes() {
    return this.arenaMeshes;
  }

  /**
   * Get drawing collider meshes for raycasting (simplified geometry)
   * @returns {THREE.Mesh[]}
   */
  getDrawingColliderMeshes() {
    return this.drawingColliderMeshes;
  }

  /**
   * Load the simplified drawing collider mesh
   * @param {boolean} visible - Whether to show the collider (for debugging/positioning)
   */
  async loadDrawingCollider(visible = false) {
    try {
      console.log("[ArenaManager] Loading drawing collider...");
      const objLoader = new OBJLoader();
      const collider = await objLoader.loadAsync(
        resolvePlayerAssetUrl("models/stadium/DrawingArena.obj", this.assetBase),
      );

      // Apply rotations to match arena orientation
      // X rotation: +90 degrees to lay the collider flat (it's modeled vertically)
      // Y rotation: 180 degrees to match arena's coordinate system
      collider.rotation.x = Math.PI / 2;
      collider.rotation.y = Math.PI;

      // Scale down slightly and raise so drawings appear in front of arena surfaces
      collider.scale.setScalar(0.99);
      collider.position.y = 20;

      // Collect meshes and apply debug material if visible
      collider.traverse((child) => {
        if (child.isMesh) {
          this.drawingColliderMeshes.push(child);
          // Drawing collider should never cast shadows
          child.castShadow = false;
          child.receiveShadow = false;

          if (visible) {
            // Debug material - semi-transparent solid green
            child.material = new THREE.MeshBasicMaterial({
              color: 0x00ff00,
              transparent: true,
              opacity: 0.7,
              side: THREE.DoubleSide,
            });
          } else {
            // Invisible material for raycasting only
            child.material = new THREE.MeshBasicMaterial({
              visible: false,
            });
          }
        }
      });

      this.drawingCollider = collider;
      this.scene.add(collider);
      this.syncArenaVisibility();

      console.log(
        `[ArenaManager] Drawing collider loaded with ${this.drawingColliderMeshes.length} meshes`,
      );
    } catch (error) {
      console.error("[ArenaManager] Failed to load drawing collider:", error);
    }
  }

  /**
   * Toggle drawing collider visibility (for debugging)
   * @param {boolean} visible
   */
  setDrawingColliderVisible(visible) {
    for (const mesh of this.drawingColliderMeshes) {
      if (visible) {
        mesh.material = new THREE.MeshBasicMaterial({
          color: 0x00ff00,
          wireframe: true,
          transparent: true,
          opacity: 0.5,
        });
      } else {
        mesh.material = new THREE.MeshBasicMaterial({
          visible: false,
        });
      }
    }
  }

  /**
   * Load the arena decoration mesh (stands, stadium surroundings)
   * @param {boolean} show - Whether to show the decoration initially
   */
  async loadArenaDecor(show = true) {
    try {
      console.log("[ArenaManager] Loading arena decoration mesh...");

      const gltf = await this.gltfLoader.loadAsync(
        resolvePlayerAssetUrl("models/stadium/arene.glb", this.assetBase),
      );
      this.arenaDecorMesh = gltf.scene;
      this.showArenaDecor = show;

      // Enable shadow receiving on decoration meshes
      this.arenaDecorMesh.traverse((child) => {
        if (child.isMesh) {
          child.receiveShadow = true;
          child.castShadow = true;
        }
      });

      this.scene.add(this.arenaDecorMesh);
      this.syncArenaVisibility();
      console.log(`[ArenaManager] Arena decoration loaded, visible: ${show}`);
    } catch (error) {
      console.error("[ArenaManager] Failed to load arena decoration:", error);
    }
  }

  /**
   * Set the visibility of the arena decoration
   * @param {boolean} visible
   */
  setArenaDecorVisible(visible) {
    this.showArenaDecor = visible;
    this.syncArenaVisibility();
  }

  /**
   * Get the current visibility state of the arena decoration
   * @returns {boolean}
   */
  isArenaDecorVisible() {
    return this.showArenaDecor;
  }
}
