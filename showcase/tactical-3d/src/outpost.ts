// Aegis Outpost: Arctic tactical 3D command & volumetric operations showcase.
// Covers an 8-unit armed Crowd squad (six on og.AnimationGraph + BoneAttachment
// rifles, two on og.CrowdAnimation), PanCamera <-> FirstPersonCamera blending
// via VirtualCamera/CameraBrain, Aurora, FogVolume, LensFlare, RectLight,
// Mirror, IrradianceRegion, River, Fluid3D + ForceField, Lines + Points,
// WorldOrigin / WorldBounds / PersistentId, bunker material hooks, hostile
// patrol drones with tracer fire, and a relay-beacon tactical mission loop.
import {
  defineComponent,
  defineEvent,
  defineResource,
  defineSystem,
  ClipAsset,
  f32,
  og,
  quat,
  str,
  u32,
  type Entity,
  type World,
} from "@origingame/engine";
import { screens } from "./screens.ts";

export const SQUAD_COUNT = 8;
export const DRONE_COUNT = 3;
/** The first squad member drawn by og.CrowdAnimation; those before it play the commando's og.AnimationGraph. */
const CROWD_FROM = 6;
/** Navigation cap and Run_02's authored planted-foot speed, in m/s (see content/anim/commando). */
const RUN_PACE = 3.7;
const RUN_STRIDE_SPEED = 4.66;
const WALK_STRIDE_SPEED = 0.75;
const PARTICLES_ARMED = 4294967295;
const TRACER_SLOTS = 3;

const ROLE_TINTS = [
  { r: 1.08, g: 1.12, b: 1.18 }, // 0: Assault slate
  { r: 1.05, g: 1.10, b: 1.16 }, // 1: Assault slate
  { r: 0.88, g: 0.96, b: 0.84 }, // 2: Heavy alpine olive
  { r: 0.86, g: 0.94, b: 0.82 }, // 3: Heavy alpine olive
  { r: 1.24, g: 1.26, b: 1.28 }, // 4: Recon arctic white
  { r: 1.20, g: 1.23, b: 1.26 }, // 5: Recon arctic white
  { r: 0.92, g: 0.86, b: 0.78 }, // 6: Engineer dark amber (CrowdAnimation)
  { r: 0.90, g: 0.84, b: 0.76 }, // 7: Engineer dark amber (CrowdAnimation)
] as const;

const DRONE_HOMES: ReadonlyArray<readonly [number, number, number, number]> = [
  [-5.8, 2.9, 10.6, 0.0],
  [5.6, 3.2, 10.2, 2.1],
  [-8.5, 4.2, -1.2, 4.2],
];

const BARRIERS: ReadonlyArray<readonly [number, number, number]> = [
  [-4.4, 7.35, 0.12],
  [4.4, 7.35, -0.12],
  [-7.2, 2.2, Math.PI * 0.5],
  [7.2, 2.8, -Math.PI * 0.5],
  [-3.2, -2.5, 0.18],
  [3.2, -2.5, -0.18],
];

function perimeter(i: number, radius = 1) {
  const angle = i * Math.PI / 4;
  return { x: Math.cos(angle) * 5.2 * radius, y: 0.07, z: 2.2 + Math.sin(angle) * 3.8 * radius };
}

export const Hostile = defineComponent("Hostile", {
  hp: u32(3),
  alive: u32(1),
  homeX: f32(0),
  homeY: f32(3),
  homeZ: f32(0),
  orbitPhase: f32(0),
});

export const TracerFade = defineComponent("TracerFade", {
  ttl: f32(0),
});

export const OutpostState = defineResource("OutpostState", {
  cameraMode: str(16, "pan"),
  formation: str(16, "perimeter"),
  rallyCount: u32(0),
  // One-based callsign, or zero when no point unit has been assigned.
  pointUnit: u32(0),
  order: str(16, ""),
  orderTicks: u32(0),
  vortexOn: u32(1),
  squadMoved: f32(0),
  fluidCount: u32(0),
  originShifts: u32(0),
  // Tactical mission loop state (100% ECS for deterministic replay).
  phase: str(16, "contact"),
  engaged: u32(0),
  dronesLeft: u32(DRONE_COUNT),
  droneMask: u32((1 << DRONE_COUNT) - 1),
  beaconProgress: f32(0),
  fireTimer: f32(0),
  enemyFireTimer: f32(0),
  shotsFired: u32(0),
  elapsedOps: f32(0),
  stanceClip: ClipAsset(),
  walkClip: ClipAsset(),
  runClip: ClipAsset(),
});

export const OutpostAction = defineEvent("OutpostAction", {
  action: str(16),
  value: str(24),
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function named(world: World, name: string): Entity {
  const e = world.find(name);
  if (e === null) throw new Error(`missing entity: ${name}`);
  return e;
}

export function startOutpost(world: World): void {
  // Large-world bounds contract (WorldOrigin is read by OutpostDirector).
  Object.assign(must(world.resource(og.WorldBounds)), {
    min: { x: -120, y: -15, z: -120 },
    max: { x: 120, y: 80, z: 120 },
    off: false,
  });

  // Optical lens flare from the outpost floodlight & radar beacon.
  Object.assign(must(world.resource(og.LensFlare)), {
    enabled: true,
    intensity: 0.035,
    ghosts: 3,
    ghostSpacing: 0.3,
    haloRadius: 0.3,
    haloThickness: 0.08,
    starburst: true,
    sun: 0.4,
    lights: 0.35,
  });

  // The look holds the clock at midnight (og.DayNight) and draws the aurora; this is the sun and
  // moon's light on the land, for its shadows' reach.
  const sun = must(world.spawn({ name: "arctic-sun" }));
  must(world.insert(sun, og.DirectionalLight, {
    color: { r: 0.7, g: 0.82, b: 1.0 },
    intensity: 1.0,
    castShadow: true,
    shadowDistance: 55,
  }));

  // Night magnitudes: one unit of light is 28 571 cd/m² (og.DirectionalLight.intensity 1 is the
  // sun), a full moon lights the snow to about 2e-6, so every local light, emissive, beam and
  // line colour here is 1e-5 to 1e-2 and auto exposure does the rest.
  // Two searchlight masts on the pad's south corners grounding the crossed plaza floodlights.
  const mastModel = must(og.load.gltf(world, "base/models/searchlight-mast"));
  for (const [i, x] of [-10.8, 10.8].entries()) {
    must(world.instantiate(mastModel, {
      name: `searchlight-mast-${i}`,
      position: { x, y: 0, z: 9.0 },
      quaternion: og.transform.fromHeading(i === 0 ? 0.78 : -0.78),
    }));
    const at = { x, y: 4.9, z: 9.0 };
    const flood = must(world.spawn({
      name: `plaza-flood-${i}`,
      position: at,
      quaternion: og.transform.lookAt(at, { x: -x * 0.22, y: 0.8, z: 2.0 }),
    }));
    must(world.insert(flood, og.SpotLight, {
      color: i ? { r: 0.21, g: 0.52, b: 1 } : { r: 0.68, g: 0.9, b: 1 },
      intensity: i ? 0.018 : 0.045,
      distance: 34,
      angle: 0.62,
      penumbra: 0.6,
      castShadow: i === 0,
    }));
  }

  const fill = must(world.spawn({ position: { x: 0, y: 5, z: 2.5 } }));
  must(world.insert(fill, og.PointLight, { color: { r: 0.52, g: 0.77, b: 1 }, intensity: 0.007, distance: 12 }));

  // A broad light from the river side catches the armour below the overhead floods.
  const rimAt = { x: 0, y: 3, z: 9 };
  const rim = must(world.spawn({ position: rimAt, quaternion: og.transform.lookAt(rimAt, { x: 0, y: 1, z: 0 }) }));
  must(world.insert(rim, og.RectLight, { width: 12, height: 1, color: { r: 0.48, g: 0.88, b: 1 }, intensity: 0.001 }));

  // The same heightfield carries the snow, the river bed and collision.
  const ridge = must(og.terrain.load(world, "base/terrain/fjord"));
  const ground = must(world.spawn({ name: "fjord" }));
  must(world.insert(ground, og.Terrain, { data: ridge.data }));
  must(world.insert(ground, og.Collider, { shape: "heightfield", mesh: ridge.geometry }));

  // Weathered arctic military concrete/steel landing pad decking.
  const padMat = must(og.render.standardMaterial(world, {
    map: must(og.load.texture(world, "base/textures/deck-diff")),
    mapRepeat: { x: 6, y: 5 },
    color: { r: 0.68, g: 0.74, b: 0.80 },
    roughness: 0.52,
    metalness: 0.24,
  }));
  const pad = must(world.spawn({ name: "landing-pad", position: { x: 0, y: 0.03, z: 2.0 } }));
  must(world.insert(pad, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: 18, height: 0.08, depth: 14 })),
    material: padMat,
    receiveShadow: true,
    castShadow: false,
  }));

  // Subtle tactical helipad ring painted onto the pad centre (72 verts = multiple of 2 & 3).
  const ringPts: number[] = [];
  const ringSegs = 36;
  for (let i = 0; i < ringSegs; i++) {
    const a0 = (i / ringSegs) * Math.PI * 2;
    const a1 = ((i + 1) / ringSegs) * Math.PI * 2;
    ringPts.push(
      Math.cos(a0) * 3.4, 0.085, 2.2 + Math.sin(a0) * 3.4,
      Math.cos(a1) * 3.4, 0.085, 2.2 + Math.sin(a1) * 3.4,
    );
  }
  const helipadRing = must(world.spawn({ name: "helipad-ring" }));
  must(world.insert(helipadRing, og.Lines, {
    geometry: must(og.render.bufferGeometry(world, { positions: new Float32Array(ringPts) })),
    mode: "segments",
    color: { r: 0.000012, g: 0.00006, b: 0.000055 },
    opacity: 0.55,
    width: 1.5,
    dashSize: 0.35,
    gapSize: 0.25,
    visible: true,
  }));

  // Procedural fortified command bunker with PersistentId + parallax watch-room windows + triplanar hull plating.
  const bunkerModel = must(og.load.gltf(world, "base/models/bunker"));
  const bunkerMats = must(og.load.gltfInfo(world, bunkerModel)).materials;
  const plateShader = must(og.load.shader(world, "base/shaders/bunker-plate"));
  if (bunkerMats[0] !== undefined) must(og.render.setMaterialShader(world, bunkerMats[0], plateShader));
  if (bunkerMats[1] !== undefined) must(og.render.setMaterialShader(world, bunkerMats[1], must(og.load.shader(world, "base/shaders/watch-room"))));
  if (bunkerMats[3] !== undefined) must(og.render.setMaterialShader(world, bunkerMats[3], plateShader));
  const bunker = must(world.instantiate(bunkerModel, { name: "command-bunker", position: { x: 0, y: 0, z: -8.5 } }));
  must(world.insert(bunker, og.PersistentId, { hi: 0xae91, lo: 1001 }));
  must(world.insert(bunker, og.Collider, { shape: "box", size: { x: 10.2, y: 3.6, z: 7.6 } }));

  // Tall lattice communications & parabolic radar tower silhouetted against the aurora.
  const radarModel = must(og.load.gltf(world, "base/models/radar-tower"));
  must(world.instantiate(radarModel, {
    name: "radar-tower",
    position: { x: 12.0, y: 0, z: -10.0 },
    quaternion: og.transform.fromHeading(-0.4),
  }));

  // Parked armored 6x6 arctic scout rover on the west snow apron with subtle warm headlights.
  const roverModel = must(og.load.gltf(world, "base/models/arctic-rover"));
  must(world.instantiate(roverModel, {
    name: "arctic-rover",
    position: { x: -11.9, y: 0, z: 2.2 },
    quaternion: og.transform.fromHeading(0.65 + Math.PI * 0.5),
  }));
  const roverLamp = must(world.spawn({ name: "rover-headlight", position: { x: -10.1, y: 1.15, z: 3.8 } }));
  must(world.insert(roverLamp, og.PointLight, { color: { r: 1.0, g: 0.82, b: 0.55 }, intensity: 0.0018, distance: 9 }));

  // Weathered arctic shipping containers & supply crate clusters framing the flanks.
  const crateModel = must(og.load.gltf(world, "base/models/shipping-crate"));
  const crates: ReadonlyArray<readonly [number, number, number, number]> = [
    [12.6, -1.8, 1.0, -0.25],
    [13.2, 4.4, 0.72, 0.45],
    [-12.6, -5.8, 0.9, 0.18],
  ];
  for (let i = 0; i < crates.length; i++) {
    const [x, z, s, h] = crates[i]!;
    must(world.instantiate(crateModel, {
      name: `shipping-crate-${i}`,
      position: { x, y: 0, z },
      scale: { x: s, y: s, z: s },
      quaternion: og.transform.fromHeading(h),
    }));
  }

  // Chest-high concrete & sandbag tactical cover barricades around the pad perimeter.
  const barrierModel = must(og.load.gltf(world, "base/models/tactical-barrier"));
  const coverColliders: Entity[] = [];
  for (let i = 0; i < BARRIERS.length; i++) {
    const [x, z, h] = BARRIERS[i]!;
    const b = must(world.instantiate(barrierModel, {
      name: `tactical-barrier-${i}`,
      position: { x, y: 0.07, z },
      quaternion: og.transform.fromHeading(h),
    }));
    must(world.insert(b, og.Collider, { shape: "box", size: { x: 2.2, y: 1.05, z: 0.7 } }));
    coverColliders.push(b);
  }

  const bayLight = must(world.spawn({
    name: "bunker-rect-light",
    position: { x: 0, y: 3.2, z: -4.2 },
    quaternion: og.transform.lookAt({ x: 0, y: 3.2, z: -4.2 }, { x: 0, y: 0, z: 3.0 }),
  }));
  must(world.insert(bayLight, og.RectLight, {
    color: { r: 1.0, g: 0.41, b: 0.1 },
    intensity: 0.004,
    width: 5.5,
    height: 1.2,
  }));

  // Relay beacon light crowning the radar tower (boosts bright cyan on beacon activation).
  const beaconLight = must(world.spawn({ name: "beacon-light", position: { x: 12.0, y: 9.6, z: -10.0 } }));
  must(world.insert(beaconLight, og.PointLight, { color: { r: 0.25, g: 0.85, b: 1.0 }, intensity: 0.006, distance: 28 }));

  for (const x of [-9, 9]) {
    const lamp = must(world.spawn({ position: { x, y: 1.8, z: -2.8 } }));
    must(world.insert(lamp, og.PointLight, { color: x < 0 ? { r: 1, g: 0.28, b: 0.05 } : { r: 0.04, g: 0.9, b: 1 }, intensity: 0.003, distance: 12 }));
  }

  // IrradianceRegion for GI light probes over the outpost plaza.
  const giRegion = must(world.spawn({ name: "outpost-gi", position: { x: 0, y: 2.5, z: -1.0 }, scale: { x: 24, y: 8, z: 24 } }));
  must(world.insert(giRegion, og.Volume, {}));
  must(world.insert(giRegion, og.IrradianceRegion, { spacing: 4.0, update: "live", intensity: 1.15 }));

  // Planar surveillance Mirror panel mounted beside the bunker bay.
  const mirrorRt = must(og.render.renderTarget(world, { width: 512, height: 512 }));
  const mirrorMat = must(og.render.standardMaterial(world, {
    color: { r: 0.92, g: 0.96, b: 1.0 },
    emissive: { r: 0.06, g: 0.42, b: 0.55 },
    emissiveIntensity: 0.000018,
    map: mirrorRt.texture,
    roughness: 0.06,
    metalness: 0.88,
  }));
  const display = { x: -6.8, y: 2.1, z: -4.4 };
  const mirror = must(world.spawn({ name: "optic-mirror", position: display }));
  must(world.insert(mirror, og.Mesh, {
    geometry: must(og.render.planeGeometry(world, { width: 3.2, height: 2.4 })),
    material: mirrorMat,
    castShadow: false,
  }));
  must(world.insert(mirror, og.Mirror, {
    target: mirrorRt.target,
    width: 512,
    height: 512,
    everyTicks: 2,
    active: true,
  }));

  // Snow-dusted Arctic conifers framing the tactical perimeter (nudged clear of rover, crates, radar tower).
  const pine = must(og.load.gltf(world, "base/models/arctic-pine"));
  const wood = must(og.load.gltfInfo(world, pine)).parts[0]!.geometry;
  const trees: Entity[] = [];
  const pines: ReadonlyArray<readonly [number, number, number]> = [
    [-14, -12, 1.15],
    [-17, -4, 1.0],
    [-18.2, 6.2, 1.2],
    [14.8, -11.5, 1.1],
    [17, -2, 1.25],
    [15.5, 7, 1.05],
    [-9, -18, 1.3],
    [9, -17, 1.2],
    [-10, -8, 0.8], [-12, -15, 1.7], [-15.5, -1.2, 0.85], [-17.5, 2.5, 1.35],
    [13.8, -14.2, 0.95], [15, -17, 1.7], [16.8, 1.8, 0.9], [19, 5, 1.5],
  ];
  for (let i = 0; i < pines.length; i++) {
    const [x, z, s] = pines[i]!;
    const tree = must(world.instantiate(pine, {
      name: `pine-${i}`, position: { x, y: 0, z }, scale: { x: s, y: s, z: s },
      quaternion: og.transform.fromHeading(i * 2.4),
    }));
    must(world.set(tree, og.Model, { sway: 0.7 }));
    must(world.insert(tree, og.Collider, { shape: "capsules", mesh: wood }));
    trees.push(tree);
  }
  must(world.resource(og.Wind)).speed = 6;

  // Winding arctic meltwater River along a spline path + volumetric FogVolume mist.
  const riverPath = must(og.path.create(world, {
    points: [
      { x: -29, y: -0.14, z: 12 },
      { x: -12, y: -0.14, z: 10.5 },
      { x: 4, y: -0.14, z: 11.8 },
      { x: 25, y: -0.14, z: 10.2 },
    ],
  }));
  const river = must(world.spawn({ name: "arctic-river" }));
  must(world.insert(river, og.Water, { medium: "glacial", foamAmount: 0.32 }));
  must(world.insert(river, og.River, { path: riverPath, width: 5.5, speed: 1.4, mist: 0.65 }));

  // A low mist lying on the river: the cameras stand clear of it and look over it.
  const fogVol = must(world.spawn({ name: "river-fog", position: { x: 0, y: 0.7, z: 11.2 }, scale: { x: 34, y: 1.4, z: 5.0 } }));
  must(world.insert(fogVol, og.Volume, { fade: 1.0 }));
  must(world.insert(fogVol, og.FogVolume, { color: { r: 0.45, g: 0.68, b: 0.88 }, density: 0.12, scattering: 0.7 }));

  // Glowing 3D plasma coolant Fluid3D containment tank + ForceField vortex + interior core glow on the east flank.
  const tank = must(world.spawn({ name: "coolant-fluid", position: { x: 6.4, y: 1.4, z: -2.6 } }));
  must(world.insert(tank, og.Fluid3D, {
    count: 140,
    size: { x: 2.2, y: 1.6, z: 2.2 },
    bounds: { x: 2.8, y: 2.8, z: 2.8 },
    radius: 0.14,
    viscosity: 0.08,
    stiffness: 0.45,
    color: { r: 0.12, g: 0.88, b: 1.0 },
    opacity: 0.88,
    reflectivity: 0.5,
    drawScale: 1.65,
    visible: true,
    seed: 17,
  }));
  const coolantGlow = must(world.spawn({ name: "coolant-glow", position: { x: 6.4, y: 1.4, z: -2.6 } }));
  must(world.insert(coolantGlow, og.PointLight, { color: { r: 0.12, g: 0.88, b: 1.0 }, intensity: 0.0025, distance: 6 }));

  const field = must(world.spawn({ name: "coolant-vortex", position: { x: 6.4, y: 1.4, z: -2.6 }, scale: { x: 2.8, y: 2.8, z: 2.8 } }));
  must(world.insert(field, og.Volume, {}));
  must(world.insert(field, og.ForceField, {
    kind: "vortex",
    direction: { x: 0, y: 1, z: 0 },
    strength: 9.5,
    enabled: true,
  }));

  // Tactical perimeter laser grid (Lines) + radar contact cloud on the west display (Points).
  const gridGeo = must(og.render.bufferGeometry(world, {
    positions: new Float32Array([
      -9, 0.25, -4, 9, 0.25, -4,
      9, 0.25, -4, 9, 0.25, 8.5,
      9, 0.25, 8.5, -9, 0.25, 8.5,
      -9, 0.25, 8.5, -9, 0.25, -4,
      -1.4, 0.1, -4, -1.4, 0.1, -2,
      1.4, 0.1, -4, 1.4, 0.1, -2,
    ]),
  }));
  const laserGrid = must(world.spawn({ name: "tactical-grid" }));
  must(world.insert(laserGrid, og.Lines, {
    geometry: gridGeo,
    mode: "segments",
    color: { r: 0.00001, g: 0.00007, b: 0.00006 },
    opacity: 0.52,
    width: 1.5,
    dashSize: 0.4,
    gapSize: 0.6,
    visible: true,
  }));

  const radarPts: number[] = [];
  for (let i = 0; i < 36; i++) {
    const a = (i / 36) * Math.PI * 2;
    const r = i % 3 === 0 ? 0.52 : 0.94;
    radarPts.push(Math.cos(a) * r, Math.sin(a) * r, 0.05);
  }
  const radarGeo = must(og.render.bufferGeometry(world, { positions: new Float32Array(radarPts) }));
  const radarCloud = must(world.spawn({ name: "radar-points", position: display }));
  must(world.insert(radarCloud, og.Points, {
    geometry: radarGeo,
    color: { r: 0.00003, g: 0.00009, b: 0.00007 },
    opacity: 0.9,
    size: 0.08,
    sizeAttenuation: true,
    visible: true,
  }));

  // Build NavMesh flush with the reinforced concrete landing pad (y = 0.07) for the 8-unit Crowd squad.
  const nav = must(og.nav.build(world, {
    min: { x: -20, y: 0.07, z: -20 },
    max: { x: 20, y: 6, z: 20 },
    colliders: [bunker, ...coverColliders, ...trees],
    agentRadius: 0.45,
    agentHeight: 1.85,
  }));

  // 8-unit armoured commando squad: 4 subtle role colourways, rifles on the 6 AnimationGraph soldiers.
  const commandoModel = must(og.load.gltf(world, "base/models/commando"));
  const commandoAnim = must(og.load.animation(world, "base/models/commando"));
  const rifleModel = must(og.load.gltf(world, "base/models/tactical-rifle"));
  const rifleGrip = quat.multiply(
    og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, -Math.PI * 0.5),
    og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, -0.18),
  );
  const clipOf = (name: string) => {
    const clip = og.anim.clip(commandoAnim, name);
    if (!clip) throw new Error(`the commando has no ${name} clip`);
    return clip;
  };
  const commandoGraph = must(og.load.animgraph(world, "base/anim/commando"));
  const squad = must(world.resource(OutpostState));
  squad.stanceClip = clipOf("Combat_Stance");
  squad.walkClip = clipOf("Walk_Fight_Forward");
  squad.runClip = clipOf("Run_02");
  for (let i = 0; i < SQUAD_COUNT; i++) {
    const unit = must(world.instantiate(commandoModel, {
      name: `commando-${i}`,
      position: perimeter(i, 0.72),
      quaternion: og.transform.fromHeading(0),
    }));
    must(world.set(unit, og.Model, { tint: ROLE_TINTS[i]! }));
    must(world.insert(unit, og.PersistentId, { hi: 0xae91, lo: 2000 + i }));
    must(world.insert(unit, og.CoverPusher, { radius: 0.5, height: 1.8, strength: 0.85 }));
    if (i >= CROWD_FROM) {
      // Drawn on the GPU as a crowd: og.CrowdAnimation poses a model that has no og.Skeleton.
      must(world.insert(unit, og.CrowdAnimation, {
        skeleton: commandoAnim.skeleton,
        clip: squad.stanceClip,
        fade: 0.14,
        offset: i * 0.17,
        loop: true,
        rate: 30,
      }));
    } else {
      must(world.insert(unit, og.Skeleton, { asset: commandoAnim.skeleton, rootMotion: "off" }));
      must(world.insert(unit, og.AnimationGraph, { asset: commandoGraph }));
      for (const bone of ["LeftFoot", "RightFoot"]) {
        const foot = must(world.spawn({ name: `commando-${i}/${bone}`, parent: unit }));
        must(world.insert(foot, og.FootLock, { skeleton: unit, bone, groundReach: 0.3, pelvisDrop: 0.08, maxDistance: 0.2, maxPlantSpeed: 1.4, release: 0.06 }));
      }
      const rifle = must(world.instantiate(rifleModel, { name: `commando-${i}/rifle`, parent: unit }));
      must(world.insert(rifle, og.BoneAttachment, { bone: "RightHand", inheritScale: false }));
      must(world.set(rifle, og.Transform, {
        position: { x: 0.04, y: 0.04, z: 0.16 },
        quaternion: rifleGrip,
        scale: { x: 1, y: 1, z: 1 },
      }));
    }
    must(world.insert(unit, og.NavAgent, {
      nav: nav.mesh,
      target: perimeter(i),
      seeking: true,
      speed: RUN_PACE,
      radius: 0.45,
      faceMovement: true,
      turnBeforeMoving: true,
      turnSpeed: 16,
    }));
    must(world.insert(unit, og.Crowd, {
      neighbours: 8,
      horizon: 2.2,
      obstacleHorizon: 0.8,
      weight: 0.7,
    }));
  }

  // 3 hostile armored recon drones patrolling the glacial river approach & west flank.
  const droneModel = must(og.load.gltf(world, "base/models/enemy-drone"));
  const droneBurst = must(og.load.emitter(world, "base/fx/drone-burst"));
  for (let i = 0; i < DRONE_COUNT; i++) {
    const [hx, hy, hz, phase] = DRONE_HOMES[i]!;
    const drone = must(world.instantiate(droneModel, {
      name: `drone-${i}`,
      position: { x: hx, y: hy, z: hz },
      quaternion: og.transform.fromHeading(Math.atan2(-hx, 2.0 - hz) + Math.PI),
    }));
    must(world.insert(drone, Hostile, { hp: 3, alive: 1, homeX: hx, homeY: hy, homeZ: hz, orbitPhase: phase }));
    const eye = must(world.spawn({ name: `drone-light-${i}`, parent: drone, position: { x: 0, y: 0.35, z: -0.55 } }));
    must(world.insert(eye, og.PointLight, { color: { r: 1.0, g: 0.12, b: 0.08 }, intensity: 0.0014, distance: 7 }));
    const burst = must(world.spawn({ name: `drone-burst-${i}`, position: { x: hx, y: hy + 0.4, z: hz } }));
    must(world.insert(burst, og.ParticleSystem, {
      emitter: droneBurst,
      visible: false,
      startTick: PARTICLES_ARMED,
      stopTick: 0,
      seed: 41 + i * 13,
    }));
  }

  // Pre-spawned night-magnitude tracer beams (squad cyan + hostile crimson) and skyward relay beam.
  for (let i = 0; i < TRACER_SLOTS; i++) {
    const beam = must(world.spawn({ name: `tracer-${i}`, position: { x: 0, y: 1.35, z: 2.0 } }));
    must(world.insert(beam, og.Beam, {
      end: { x: 0, y: 2.5, z: 8.0 },
      width: 0.11,
      color: { r: 0.0012, g: 0.0068, b: 0.0085 },
      opacity: 0,
      segments: 8,
      jitter: 0.025,
      seed: 101 + i * 7,
      look: "emissive",
    }));
    must(world.insert(beam, TracerFade, { ttl: 0 }));
  }
  const enemyBeam = must(world.spawn({ name: "enemy-tracer", position: { x: 0, y: 3.0, z: 10.0 } }));
  must(world.insert(enemyBeam, og.Beam, {
    end: { x: 0, y: 1.2, z: 2.0 },
    width: 0.12,
    color: { r: 0.0085, g: 0.0008, b: 0.0006 },
    opacity: 0,
    segments: 8,
    jitter: 0.03,
    seed: 211,
    look: "emissive",
  }));
  must(world.insert(enemyBeam, TracerFade, { ttl: 0 }));

  const relayBeam = must(world.spawn({ name: "relay-beam", position: { x: 12.0, y: 6.4, z: -10.0 } }));
  must(world.insert(relayBeam, og.Beam, {
    end: { x: 12.0, y: 48.0, z: -10.0 },
    width: 0.55,
    color: { r: 0.0008, g: 0.0048, b: 0.0064 },
    opacity: 0,
    segments: 14,
    jitter: 0.04,
    seed: 307,
    look: "emissive",
  }));

  // Dual cameras blended via CameraBrain + VirtualCamera:
  // 1) PanCamera (Tactical RTS elevated vista framing river, rover, cover, squad, bunker, radar & aurora)
  // 2) FirstPersonCamera (Recon leader eye-level view looking across the squad toward the bunker & aurora)
  const panVcam = must(world.spawn({ name: "pan-vcam", position: { x: 0, y: 8, z: 20 } }));
  must(world.insert(panVcam, og.VirtualCamera, { priority: 20, fov: 39 }));
  const panRig = must(world.spawn({ name: "pan-rig", position: { x: 0, y: 1.9, z: 1.35 } }));
  must(world.insert(panRig, og.PanCamera, {
    distance: 21.8,
    minDistance: 10,
    maxDistance: 36,
    pitch: 0.44,
    yaw: 0.14,
    vcam: panVcam,
    enabled: true,
  }));

  const fpsVcam = must(world.spawn({ name: "fps-vcam", position: { x: -2.2, y: 1.72, z: 12 } }));
  must(world.insert(fpsVcam, og.VirtualCamera, { priority: 10, fov: 60 }));
  const recon = must(world.spawn({ name: "recon-fp", position: { x: -2.2, y: 0.07, z: 12 } }));
  must(world.insert(recon, og.FirstPersonCamera, {
    eyeOffset: { x: 0, y: 1.68, z: 0 },
    yaw: -0.19,
    pitch: 0.14,
    vcam: fpsVcam,
    enabled: false,
  }));

  Object.assign(must(world.resource(og.CameraBrain)), { enabled: true, blendTime: 0.35 });

  // Arctic command ambient audio + tactical combat & relay SFX.
  const ambient = must(og.load.sound(world, "base/sounds/outpost-ambient"));
  const audio = must(world.spawn({ name: "outpost-audio" }));
  must(world.insert(audio, og.AudioSource, { sound: ambient, bus: "music", loop: true, volume: 0.55, playing: true }));

  const sfxDefs: ReadonlyArray<readonly [string, string, number]> = [
    ["sfx-rifle", "base/sounds/pulse-rifle", 0.52],
    ["sfx-drone", "base/sounds/drone-destroy", 0.72],
    ["sfx-beacon", "base/sounds/beacon-lock", 0.75],
  ];
  for (const [name, asset, volume] of sfxDefs) {
    const s = must(world.spawn({ name }));
    must(world.insert(s, og.AudioSource, {
      sound: must(og.load.sound(world, asset)),
      bus: "sfx",
      loop: false,
      volume,
      playing: false,
      retrigger: true,
    }));
  }

  must(og.input.defineAction(world, { name: "toggleCam", label: "Switch View", actionMap: "gameplay", bindings: [{ control: "KeyV" }] }));
  must(og.input.defineAction(world, { name: "rallySquad", label: "Rally Squad", actionMap: "gameplay", bindings: [{ control: "KeyR" }] }));
  must(og.input.defineAction(world, { name: "toggleVortex", label: "Coolant Vortex", actionMap: "gameplay", bindings: [{ control: "KeyF" }] }));
  must(og.input.defineAction(world, { name: "engageHostiles", label: "Engage Hostiles", actionMap: "gameplay", bindings: [{ control: "KeyE" }] }));
  must(og.input.defineAction(world, { name: "activateBeacon", label: "Activate Relay", actionMap: "gameplay", bindings: [{ control: "KeyB" }] }));
}

function setCameraMode(world: World, mode: string): void {
  const st = must(world.resource(OutpostState));
  const isFps = mode === "fps";
  st.cameraMode = isFps ? "fps" : "pan";
  must(world.set(named(world, "pan-vcam"), og.VirtualCamera, { priority: isFps ? 10 : 30 }));
  must(world.set(named(world, "fps-vcam"), og.VirtualCamera, { priority: isFps ? 30 : 10 }));
  must(world.set(named(world, "pan-rig"), og.PanCamera, { enabled: !isFps }));
  must(world.set(named(world, "recon-fp"), og.FirstPersonCamera, { enabled: isFps }));
  og.assert.reachable("tactical camera switched", { mode: st.cameraMode });
}

function issueRally(world: World, form: string): void {
  const st = must(world.resource(OutpostState));
  st.formation = form === "wedge" ? "wedge" : "perimeter";
  st.rallyCount += 1;
  const wedge = st.formation === "wedge";
  const units = Array.from({ length: SQUAD_COUNT }, (_, i) => named(world, `commando-${i}`));
  const slots = units.map((_, i) => wedge
    ? { x: (i - 3.5) * 1.45, y: 0.07, z: 1.5 + Math.abs(i - 3.5) * 1.1 }
    : perimeter(i));
  if (st.pointUnit) {
    const [leader] = units.splice(st.pointUnit - 1, 1);
    const [target] = slots.splice(wedge ? 3 : 6, 1);
    must(world.set(leader!, og.NavAgent, { target: target!, seeking: true }));
  }
  const assigned = must(og.nav.formationSlots(units.map(unit => must(world.get(unit, og.Transform)).position), slots));
  units.forEach((unit, i) => must(world.set(unit, og.NavAgent, { target: slots[assigned[i]!]!, seeking: true })));
  og.assert.reachable("squad crowd rallied", { formation: st.formation });
}

function triggerSfx(world: World, name: string): void {
  must(world.set(named(world, name), og.AudioSource, { playing: true }));
}

function resetMission(world: World): void {
  const st = must(world.resource(OutpostState));
  st.phase = "contact";
  st.engaged = 0;
  st.dronesLeft = DRONE_COUNT;
  st.droneMask = (1 << DRONE_COUNT) - 1;
  st.beaconProgress = 0;
  st.fireTimer = 0;
  st.enemyFireTimer = 0;
  st.shotsFired = 0;
  st.elapsedOps = 0;
  st.pointUnit = 0;
  st.rallyCount = 0;
  st.order = "";
  st.orderTicks = 0;
  for (let i = 0; i < DRONE_COUNT; i++) {
    const [hx, hy, hz, phase] = DRONE_HOMES[i]!;
    const drone = named(world, `drone-${i}`);
    must(world.set(drone, Hostile, { hp: 3, alive: 1, homeX: hx, homeY: hy, homeZ: hz, orbitPhase: phase }));
    must(world.set(drone, og.Model, { visible: true }));
    must(world.set(drone, og.Transform, { position: { x: hx, y: hy, z: hz } }));
    must(world.set(named(world, `drone-light-${i}`), og.PointLight, { intensity: 0.0014 }));
    must(world.set(named(world, `drone-burst-${i}`), og.ParticleSystem, { visible: false, startTick: PARTICLES_ARMED, stopTick: PARTICLES_ARMED }));
  }
  for (let i = 0; i < TRACER_SLOTS; i++) {
    const b = named(world, `tracer-${i}`);
    must(world.set(b, og.Beam, { opacity: 0 }));
    must(world.set(b, TracerFade, { ttl: 0 }));
  }
  const eb = named(world, "enemy-tracer");
  must(world.set(eb, og.Beam, { opacity: 0 }));
  must(world.set(eb, TracerFade, { ttl: 0 }));
  must(world.set(named(world, "relay-beam"), og.Beam, { opacity: 0 }));
  must(world.set(named(world, "beacon-light"), og.PointLight, { intensity: 0.006 }));
  setCameraMode(world, "pan");
  issueRally(world, "perimeter");
  st.rallyCount = 0;
  screens.request(world, "go", "playing");
}

export const OutpostDirector = defineSystem(
  "OutpostDirector",
  {
    reads: [OutpostAction],
    writes: [
      OutpostState,
      screens.Request,
      Hostile,
      TracerFade,
      og.VirtualCamera,
      og.PanCamera,
      og.FirstPersonCamera,
      og.NavAgent,
      og.ForceField,
      og.CrowdAnimation,
      og.AnimationGraph,
      og.Beam,
      og.ParticleSystem,
      og.PointLight,
      og.Model,
      og.AudioSource,
      og.Transform,
    ],
    access: {
      read: [og.Fluid3D],
      resources: [og.Input, og.WorldOrigin],
    },
  },
  (_q, time, world) => {
    const st = must(world.resource(OutpostState));
    if (st.orderTicks) st.orderTicks--;
    const { cameraMode, rallyCount, vortexOn, pointUnit, engaged, phase } = st;
    if (st.phase !== "cleared") st.elapsedOps += time.scaledDt;

    for (const ev of world.events(OutpostAction)) {
      if (ev.action === "point") {
        const unit = Number(ev.value);
        if (Number.isInteger(unit) && unit >= 0 && unit <= SQUAD_COUNT) st.pointUnit = unit;
      } else if (ev.action === "cam") {
        setCameraMode(world, ev.value);
      } else if (ev.action === "rally") {
        issueRally(world, ev.value);
      } else if (ev.action === "vortex") {
        const on = ev.value === "on" || (ev.value === "" && st.vortexOn === 0);
        st.vortexOn = on ? 1 : 0;
        must(world.set(named(world, "coolant-vortex"), og.ForceField, { enabled: on }));
        og.assert.reachable("coolant force field toggled", { on: st.vortexOn });
      } else if (ev.action === "engage" && st.phase === "contact") {
        const on = ev.value === "off" ? 0 : (ev.value === "on" ? 1 : (st.engaged === 0 ? 1 : 0));
        st.engaged = on;
        if (on === 1) {
          st.fireTimer = 0.24;
          st.enemyFireTimer = 0.50;
        }
      } else if (ev.action === "beacon" && st.phase === "beacon") {
        st.phase = "charging";
        st.beaconProgress = 0;
        must(world.set(named(world, "relay-beam"), og.Beam, { opacity: 0.85 }));
        must(world.set(named(world, "beacon-light"), og.PointLight, { intensity: 0.018 }));
        triggerSfx(world, "sfx-beacon");
        og.assert.reachable("relay beacon activated");
      } else if (ev.action === "restart") {
        resetMission(world);
        return;
      }
    }

    if (og.input.isActionJustPressed(world, "toggleCam")) {
      setCameraMode(world, st.cameraMode === "pan" ? "fps" : "pan");
    }
    if (og.input.isActionJustPressed(world, "rallySquad")) {
      issueRally(world, st.formation === "perimeter" ? "wedge" : "perimeter");
    }
    if (og.input.isActionJustPressed(world, "toggleVortex")) {
      const on = st.vortexOn === 0;
      st.vortexOn = on ? 1 : 0;
      must(world.set(named(world, "coolant-vortex"), og.ForceField, { enabled: on }));
    }
    if (og.input.isActionJustPressed(world, "engageHostiles") && st.phase === "contact") {
      st.engaged = st.engaged === 0 ? 1 : 0;
    }
    if (og.input.isActionJustPressed(world, "activateBeacon") && st.phase === "beacon") {
      st.phase = "charging";
      st.beaconProgress = 0;
      must(world.set(named(world, "relay-beam"), og.Beam, { opacity: 0.85 }));
      must(world.set(named(world, "beacon-light"), og.PointLight, { intensity: 0.018 }));
      triggerSfx(world, "sfx-beacon");
      og.assert.reachable("relay beacon activated");
    }

    const order = cameraMode !== st.cameraMode ? "cam"
      : rallyCount !== st.rallyCount ? "rally"
      : vortexOn !== st.vortexOn ? "vortex"
      : pointUnit !== st.pointUnit ? "point"
      : engaged !== st.engaged && st.engaged === 1 ? "engage"
      : phase !== st.phase && st.phase === "charging" ? "beacon" : "";
    if (order) {
      st.order = order;
      st.orderTicks = 84;
    }

    // Fade active tracer beams deterministically.
    for (let i = 0; i < TRACER_SLOTS; i++) {
      const b = named(world, `tracer-${i}`);
      const fade = must(world.get(b, TracerFade));
      if (fade.ttl > 0) {
        const next = Math.max(0, fade.ttl - time.scaledDt);
        must(world.set(b, TracerFade, { ttl: next }));
        must(world.set(b, og.Beam, { opacity: next > 0 ? Math.min(0.95, next / 0.08) : 0 }));
      }
    }
    const eb = named(world, "enemy-tracer");
    const eFade = must(world.get(eb, TracerFade));
    if (eFade.ttl > 0) {
      const next = Math.max(0, eFade.ttl - time.scaledDt);
      must(world.set(eb, TracerFade, { ttl: next }));
      must(world.set(eb, og.Beam, { opacity: next > 0 ? Math.min(0.95, next / 0.08) : 0 }));
    }

    // Deterministic patrol hover for live hostile drones.
    const liveDrones: number[] = [];
    for (let i = 0; i < DRONE_COUNT; i++) {
      const drone = named(world, `drone-${i}`);
      const h = must(world.get(drone, Hostile));
      if (h.alive === 0) continue;
      liveDrones.push(i);
      const t = time.elapsed * 0.85 + h.orbitPhase;
      const px = h.homeX + Math.sin(t) * 1.45;
      const py = h.homeY + Math.sin(t * 2.1) * 0.28;
      const pz = h.homeZ + Math.cos(t * 0.7) * 0.75;
      must(world.set(drone, og.Transform, {
        position: { x: px, y: py, z: pz },
        quaternion: og.transform.fromHeading(Math.atan2(-px, 2.0 - pz) + Math.PI),
      }));
    }

    // Squad firefight against hostile drones once weapons-free is engaged.
    if (st.engaged === 1 && liveDrones.length > 0) {
      st.fireTimer += time.scaledDt;
      if (st.fireTimer >= 0.26) {
        st.fireTimer -= 0.26;
        const targetIdx = liveDrones[0]!;
        const shooterIdx = st.shotsFired % CROWD_FROM;
        const slot = st.shotsFired % TRACER_SLOTS;
        st.shotsFired += 1;
        const shooterPos = must(world.get(named(world, `commando-${shooterIdx}`), og.Transform)).position;
        const drone = named(world, `drone-${targetIdx}`);
        const dronePos = must(world.get(drone, og.Transform)).position;
        const beam = named(world, `tracer-${slot}`);
        must(world.set(beam, og.Transform, { position: { x: shooterPos.x, y: shooterPos.y + 1.35, z: shooterPos.z } }));
        must(world.set(beam, og.Beam, { end: { x: dronePos.x, y: dronePos.y + 0.45, z: dronePos.z }, opacity: 0.95 }));
        must(world.set(beam, TracerFade, { ttl: 0.24 }));
        triggerSfx(world, "sfx-rifle");

        const h = must(world.get(drone, Hostile));
        const nextHp = h.hp > 0 ? h.hp - 1 : 0;
        if (nextHp === 0) {
          must(world.set(drone, Hostile, { hp: 0, alive: 0 }));
          must(world.set(drone, og.Model, { visible: false }));
          must(world.set(named(world, `drone-light-${targetIdx}`), og.PointLight, { intensity: 0 }));
          const burst = named(world, `drone-burst-${targetIdx}`);
          must(world.set(burst, og.Transform, { position: { x: dronePos.x, y: dronePos.y + 0.4, z: dronePos.z } }));
          must(world.set(burst, og.ParticleSystem, { visible: true, startTick: time.tick, stopTick: time.tick + 28 }));
          triggerSfx(world, "sfx-drone");
          st.dronesLeft = Math.max(0, st.dronesLeft - 1);
          st.droneMask = st.droneMask & ~(1 << targetIdx);
          og.assert.reachable("hostile drone neutralized", { drone: targetIdx, remaining: st.dronesLeft });
          if (st.dronesLeft === 0 && st.phase === "contact") {
            st.phase = "beacon";
            st.engaged = 0;
            og.assert.reachable("all hostiles neutralized");
          }
        } else {
          must(world.set(drone, Hostile, { hp: nextHp }));
        }
      }

      st.enemyFireTimer += time.scaledDt;
      if (st.enemyFireTimer >= 0.56 && st.dronesLeft > 0) {
        st.enemyFireTimer -= 0.56;
        const attackerIdx = liveDrones[liveDrones.length - 1]!;
        const dronePos = must(world.get(named(world, `drone-${attackerIdx}`), og.Transform)).position;
        const victimIdx = (st.shotsFired + 2) % SQUAD_COUNT;
        const victimPos = must(world.get(named(world, `commando-${victimIdx}`), og.Transform)).position;
        must(world.set(eb, og.Transform, { position: { x: dronePos.x, y: dronePos.y + 0.3, z: dronePos.z } }));
        must(world.set(eb, og.Beam, { end: { x: victimPos.x, y: victimPos.y + 1.15, z: victimPos.z }, opacity: 0.92 }));
        must(world.set(eb, TracerFade, { ttl: 0.24 }));
      }
    }

    // Relay beacon charge & sector secured completion.
    if (st.phase === "charging") {
      st.beaconProgress = Math.min(1, st.beaconProgress + time.scaledDt / 1.5);
      const pulse = 0.015 + 0.006 * Math.sin(time.elapsed * 12);
      must(world.set(named(world, "beacon-light"), og.PointLight, { intensity: pulse }));
      if (st.beaconProgress >= 1) {
        st.phase = "cleared";
        screens.request(world, "go", "cleared");
        og.assert.reachable("outpost sector secured");
      }
    }

    // Both animation paths use actual ground speed, including braking and avoidance.
    let moved = 0;
    for (let i = 0; i < SQUAD_COUNT; i++) {
      const unit = named(world, `commando-${i}`);
      const at = must(world.get(unit, og.Transform)).position;
      const start = perimeter(i, 0.72);
      moved += Math.hypot(at.x - start.x, at.z - start.z);
      const v = must(world.get(unit, og.NavAgent)).velocity;
      if (i < CROWD_FROM) {
        const previous = must(world.get(unit, og.AnimationGraph)).params[0] ?? 0;
        const speed = og.anim.gaitSpeed(previous, v, time.scaledDt, 36, 1);
        must(og.anim.setParams(world, unit, { speed }));
      } else {
        // Keep the same stride through braking
        // and use separate start/stop thresholds so residual drift cannot chatter.
        const play = must(world.get(unit, og.CrowdAnimation));
        const previous = play.clip === st.stanceClip ? 0 : play.speed * (play.clip === st.runClip ? RUN_STRIDE_SPEED : WALK_STRIDE_SPEED);
        const speed = og.anim.gaitSpeed(previous, v, time.scaledDt, 36, 1);
        const moving = speed > (play.clip === st.stanceClip ? 0.1 : 0.05);
        const running = speed > (play.clip === st.runClip ? 1.2 : 1.6);
        const clip = running ? st.runClip : moving ? st.walkClip : st.stanceClip;
        const playback = moving ? Math.fround(speed / (running ? RUN_STRIDE_SPEED : WALK_STRIDE_SPEED)) : 1;
        if (play.clip !== clip || play.speed !== playback) {
          must(world.set(unit, og.CrowdAnimation, { clip, speed: playback }));
        }
      }
    }
    st.squadMoved = moved;
    if (moved > 1.5) og.assert.reachable("crowd squad navigates outpost");

    // A particle readback copies the full tank. Sample twice a second.
    if (time.tick > 0 && time.tick % 30 === 0) {
      st.fluidCount = must(og.physics.fluid3dParticles(world, named(world, "coolant-fluid"))).length;
      if (st.fluidCount > 0) og.assert.reachable("3D coolant fluid active");
    }
    const orig = world.resource(og.WorldOrigin);
    if (orig.ok) st.originShifts = orig.value.shifts;
  },
);

export const outpostCommands = {
  cam: (world: World, [mode = "fps"]: readonly string[]) => {
    og.input.intent(world, OutpostAction, { action: "cam", value: mode });
  },
  rally: (world: World, [form = "wedge"]: readonly string[]) => {
    og.input.intent(world, OutpostAction, { action: "rally", value: form });
  },
  vortex: (world: World, [mode = ""]: readonly string[]) => {
    og.input.intent(world, OutpostAction, { action: "vortex", value: mode });
  },
  engage: (world: World, [mode = "on"]: readonly string[]) => {
    og.input.intent(world, OutpostAction, { action: "engage", value: mode });
  },
  beacon: (world: World) => {
    og.input.intent(world, OutpostAction, { action: "beacon", value: "" });
  },
  restart: (world: World) => {
    og.input.intent(world, OutpostAction, { action: "restart", value: "" });
  },
};

export function outpostFacts(world: World) {
  const st = must(world.resource(OutpostState));
  const brain = must(world.resource(og.CameraBrain));
  const live = world.nameOf(brain.live);
  let crowdRunning = 0;
  for (let i = CROWD_FROM; i < SQUAD_COUNT; i++) {
    if (must(world.get(named(world, `commando-${i}`), og.CrowdAnimation)).clip === st.runClip) crowdRunning++;
  }
  return {
    cameraMode: live === "fps-vcam" ? "fps" : live === "pan-vcam" ? "pan" : "",
    cameraBlend: brain.blend,
    crowdRunning,
    pointUnit: st.pointUnit,
    formation: st.formation,
    rallyCount: st.rallyCount,
    vortexOn: st.vortexOn,
    squadMoved: Number(st.squadMoved.toFixed(2)),
    fluidCount: st.fluidCount,
    originShifts: st.originShifts,
    phase: st.phase,
    engaged: st.engaged,
    dronesLeft: st.dronesLeft,
    beaconProgress: Number(st.beaconProgress.toFixed(2)),
  };
}
