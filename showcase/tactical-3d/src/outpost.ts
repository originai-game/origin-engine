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
  vec3,
  type Entity,
  type Vector3,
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
const TRACER_LIFETIME = 0.085;
/** The effect pack is authored for daylight: this brings its flames, glow and light to the night's magnitudes. The rifles have their own sound and the command view must not shake, so each spawn also sets volume and shake to 0. */
const FX_NIGHT = { r: 0.0015, g: 0.0015, b: 0.0015 };
const TRACERS = ["squad-tracer", "enemy-tracer"] as const;
// The radar stands east of the station, clear of its coolant wing; the relay beacon crowns it.
const RADAR = { x: 13.2, y: 0, z: -11.5 };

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
  [-9.5, 1.65, 2.2, 4.2],
];

const BARRIERS: ReadonlyArray<readonly [number, number, number]> = [
  [-4.4, 7.35, 0.12],
  [4.4, 7.35, -0.12],
  [-6.1, 2.2, Math.PI * 0.5],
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
  suppressedUnit: u32(0),
  suppression: f32(0),
  intercepted: u32(0),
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
    intensity: 0.006,
    ghosts: 3,
    ghostSpacing: 0.3,
    haloRadius: 0.3,
    haloThickness: 0.08,
    starburst: true,
    sun: 0.4,
    lights: 0.35,
  });

  // A light snowfall under a nearly open sky: the flakes take the lamps' light and the aurora stays.
  Object.assign(must(world.resource(og.Weather)), { kind: "snow", intensity: 0.45, cover: 0.04, change: 0 });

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
  // Two searchlight masts on the pad's south corners, each turned to the pad. A mast's lens is
  // 4.258 m up and 0.218 m ahead of its axis and looks 25 degrees below its heading
  // (content/models/searchlight-mast.ts); its flood starts 5 cm out along that line, clear of
  // the lamp head.
  const mastModel = must(og.load.gltf(world, "base/models/searchlight-mast"));
  for (const [i, x] of [-10.8, 10.8].entries()) {
    const heading = Math.atan2(-x * 1.22, 2.0 - 9.0);
    must(world.instantiate(mastModel, {
      name: `searchlight-mast-${i}`,
      position: { x, y: 0, z: 9.0 },
      quaternion: og.transform.fromHeading(heading),
    }));
    const along = (d: number) => {
      const ahead = 0.218 + 0.9063 * d;
      return { x: x + ahead * Math.sin(heading), y: 4.258 - 0.4226 * d, z: 9.0 + ahead * Math.cos(heading) };
    };
    const flood = must(world.spawn({
      name: `plaza-flood-${i}`,
      position: along(0.05),
      quaternion: og.transform.lookAt(along(0.05), along(1)),
    }));
    must(world.insert(flood, og.SpotLight, {
      color: i ? { r: 0.21, g: 0.52, b: 1 } : { r: 0.68, g: 0.9, b: 1 },
      intensity: i ? 0.008 : 0.012,
      distance: 34,
      angle: 0.62,
      penumbra: 0.6,
      castShadow: true,
    }));
  }

  // Two warm work lamps under the bunker's eave throw the squad's shadows across the pad, and a
  // thin haze over the plaza shows every lamp's cone.
  for (const [i, x] of [-1.53, 1.53].entries()) {
    const at = { x, y: 3.4, z: -4.3 };
    const lamp = must(world.spawn({ name: `eave-lamp-${i}`, position: at, quaternion: og.transform.lookAt(at, { x: x * 2.4, y: 0, z: 4.5 }) }));
    must(world.insert(lamp, og.SpotLight, {
      color: { r: 1, g: 0.62, b: 0.3 }, intensity: 0.006, distance: 22, angle: 0.72, penumbra: 0.7, radius: 0.08, castShadow: true,
    }));
  }
  const haze = must(world.spawn({ name: "plaza-haze", position: { x: 0, y: 3.2, z: 1 }, scale: { x: 30, y: 6.4, z: 26 } }));
  must(world.insert(haze, og.Volume, { fade: 3 }));
  must(world.insert(haze, og.FogVolume, { color: { r: 0.82, g: 0.9, b: 1 }, density: 0.003, scattering: 0.9 }));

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
    roughness: 0.3,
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

  // Frostline 07 command station. Its panes look into lit watch rooms.
  const bunkerModel = must(og.load.gltf(world, "base/models/bunker"));
  const bunkerInfo = must(og.load.gltfInfo(world, bunkerModel));
  const glass = bunkerInfo.materials[bunkerInfo.materialNames.indexOf("window-glow")]!;
  must(og.render.setMaterialShader(world, glass, must(og.load.shader(world, "base/shaders/watch-room"))));
  const bunker = must(world.instantiate(bunkerModel, { name: "command-bunker", position: { x: 0, y: 0, z: -8.5 } }));
  must(world.insert(bunker, og.PersistentId, { hi: 0xae91, lo: 1001 }));
  must(world.insert(bunker, og.Collider, { shape: "box", size: { x: 10.2, y: 3.6, z: 7.6 }, offset: { x: 0, y: 1.8, z: 0 } }));

  // Kestrel 07 coastal radar east of the station, its dish turned to the fjord.
  const radarModel = must(og.load.gltf(world, "base/models/radar-tower"));
  must(world.instantiate(radarModel, {
    name: "radar-tower",
    position: RADAR,
    quaternion: og.transform.fromHeading(0.5),
  }));

  // The patrol's 4x4 parked on the west snow apron, its nose to the pad, with subtle warm headlights.
  const roverModel = must(og.load.gltf(world, "base/models/arctic-rover"));
  must(world.instantiate(roverModel, {
    name: "arctic-rover",
    position: { x: -11.9, y: 0, z: 2.2 },
    quaternion: og.transform.fromHeading(0.65),
  }));
  const roverLamp = must(world.spawn({ name: "rover-headlight", position: { x: -10.1, y: 1.15, z: 3.8 } }));
  must(world.insert(roverLamp, og.PointLight, { color: { r: 1.0, g: 0.82, b: 0.55 }, intensity: 0.0018, distance: 9 }));

  // Three 20-foot containers (6.06 m along their own X, 2.44 m across) walling the flanks: two in
  // a row east of the pad, one beyond the rover to the west.
  const crateModel = must(og.load.gltf(world, "base/models/shipping-crate"));
  const crates: ReadonlyArray<readonly [number, number, number]> = [
    [13.7, 1.6, 1.52],
    [13.5, -5.4, 1.63],
    [-15.3, 5.6, 1.42],
  ];
  for (let i = 0; i < crates.length; i++) {
    const [x, z, h] = crates[i]!;
    must(world.instantiate(crateModel, {
      name: `shipping-crate-${i}`,
      position: { x, y: 0, z },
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
    must(world.insert(b, og.Collider, { shape: "box", size: { x: 2.2, y: 1.05, z: 0.7 }, offset: { x: 0, y: 0.525, z: 0 } }));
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
  const beaconLight = must(world.spawn({ name: "beacon-light", position: { x: RADAR.x, y: 9.6, z: RADAR.z } }));
  must(world.insert(beaconLight, og.PointLight, { color: { r: 0.25, g: 0.85, b: 1.0 }, intensity: 0.006, distance: 28 }));

  for (const x of [-9, 9]) {
    const lamp = must(world.spawn({ position: { x, y: 1.8, z: -2.8 } }));
    must(world.insert(lamp, og.PointLight, { color: x < 0 ? { r: 1, g: 0.28, b: 0.05 } : { r: 0.04, g: 0.9, b: 1 }, intensity: 0.003, distance: 12 }));
  }

  // IrradianceRegion for GI light probes over the outpost plaza.
  const giRegion = must(world.spawn({ name: "outpost-gi", position: { x: 0, y: 2.5, z: -1.0 }, scale: { x: 24, y: 8, z: 24 } }));
  must(world.insert(giRegion, og.Volume, {}));
  must(world.insert(giRegion, og.IrradianceRegion, { spacing: 4.0, update: "live", intensity: 1.15 }));

  // A field display on its stand at the pad's west edge, turned to the squad: a planar mirror
  // under the radar's contact plot, in the stand's 2.4 x 1.8 m opening.
  const mirrorRt = must(og.render.renderTarget(world, { width: 512, height: 512 }));
  const mirrorMat = must(og.render.standardMaterial(world, {
    color: { r: 0.92, g: 0.96, b: 1.0 },
    emissive: { r: 0.06, g: 0.42, b: 0.55 },
    emissiveIntensity: 0.000018,
    map: mirrorRt.texture,
    roughness: 0.06,
    metalness: 0.88,
  }));
  const display = { x: -10.4, y: 1.75, z: -2.0 };
  const displayTurn = og.transform.fromHeading(0.8);
  must(world.instantiate(must(og.load.gltf(world, "base/models/field-display")), {
    name: "field-display",
    position: { x: display.x, y: 0, z: display.z },
    quaternion: displayTurn,
  }));
  const mirror = must(world.spawn({ name: "optic-mirror", position: display, quaternion: displayTurn }));
  must(world.insert(mirror, og.Mesh, {
    geometry: must(og.render.planeGeometry(world, { width: 2.4, height: 1.8 })),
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

  // Spruce round the perimeter, clear of the rover, the crates, the station's wings and the radar.
  const stand = (["tall", "mid", "sapling", "dead"] as const).map((kind) => {
    const model = must(og.load.gltf(world, `base/models/boreal-${kind}`));
    return { model, wood: must(og.load.gltfInfo(world, model)).parts[0]!.geometry };
  });
  const [TALL, MID, SAPLING, DEAD] = [0, 1, 2, 3];
  const trees: Entity[] = [];
  const pines: ReadonlyArray<readonly [number, number, number, number]> = [
    [-14, -12, MID, 1.1],
    [-17, -4, TALL, 0.9],
    [-18.2, 6.2, MID, 1.15],
    [20.5, -15, TALL, 0.95],
    [17, -2, MID, 1.2],
    [16.5, 7.5, MID, 1.0],
    [-9, -18, TALL, 1.1],
    [9, -17.5, TALL, 1.0],
    [-12.8, -3.2, SAPLING, 1.1],
    [-12, -15.5, TALL, 1.1],
    [-15.5, -1.2, SAPLING, 1.2],
    [-17.5, 2.5, DEAD, 1.0],
    [22, -10.5, MID, 0.9],
    [19, -18.5, TALL, 1.15],
    [16.8, 1.8, SAPLING, 1.0],
    [20, 4.5, TALL, 1.05],
  ];
  for (let i = 0; i < pines.length; i++) {
    const [x, z, kind, s] = pines[i]!;
    const { model, wood } = stand[kind]!;
    const tree = must(world.instantiate(model, {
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
    const r = i % 3 === 0 ? 0.42 : 0.76;
    radarPts.push(Math.cos(a) * r, Math.sin(a) * r, 0.05);
  }
  const radarGeo = must(og.render.bufferGeometry(world, { positions: new Float32Array(radarPts) }));
  const radarCloud = must(world.spawn({ name: "radar-points", position: display, quaternion: displayTurn }));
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
  const pose = riflePose(-0.09);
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
      must(world.insert(unit, og.Weathered, {}));
      for (const bone of ["LeftFoot", "RightFoot"]) {
        const foot = must(world.spawn({ name: `commando-${i}/${bone}`, parent: unit }));
        must(world.insert(foot, og.FootLock, { skeleton: unit, bone, groundReach: 0.3, pelvisDrop: 0.08, maxDistance: 0.2, maxPlantSpeed: 1.4, release: 0.06 }));
      }
      const rifle = must(world.instantiate(rifleModel, { name: `commando-${i}/rifle`, parent: unit }));
      must(world.insert(rifle, og.BoneAttachment, { bone: "RightHand", inheritScale: false }));
      must(world.set(rifle, og.Transform, pose.attachment));
      for (const { bone, target, targetQuaternion, side } of pose.hands) {
        const hand = must(world.spawn({ name: `commando-${i}/${bone}`, parent: unit, bare: true }));
        must(world.insert(hand, og.IkChain, {
          skeleton: unit, bone, space: "model", originBone: "RightArm", axisBone: "LeftArm", solver: "twoBone",
          target, targetQuaternion, rotationWeight: 1,
          pole: { x: 0.2 + side * 0.42, y: -0.5, z: 0.03 },
        }));
      }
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
  for (const name of TRACERS) {
    const beam = must(world.spawn({ name, position: { x: 0, y: 1.35, z: 2.0 } }));
    must(world.insert(beam, og.Beam, {
      end: { x: 0, y: 2.5, z: 8.0 },
      width: 0.024,
      color: name === "squad-tracer" ? { r: 0.0005, g: 0.003, b: 0.004 } : { r: 0.005, g: 0.0006, b: 0.0004 },
      opacity: 0,
      segments: 1,
      jitter: 0,
      look: "emissive",
    }));
    must(world.insert(beam, TracerFade, { ttl: 0 }));
  }

  const relayBeam = must(world.spawn({ name: "relay-beam", position: { x: RADAR.x, y: 6.4, z: RADAR.z } }));
  must(world.insert(relayBeam, og.Beam, {
    end: { x: RADAR.x, y: 48.0, z: RADAR.z },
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

  for (const fx of ["muzzle", "impact"]) must(og.load.vfx(world, `base/vfx/cinematic-realism/${fx}`));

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

function obstruction(world: World, origin: Vector3, target: Vector3) {
  const direction = vec3.sub(target, origin);
  return must(og.physics.castRay(world, { origin, direction, maxDistance: vec3.length(direction) }));
}

// Rotate both grips around the stock, never around either wrist.
function riflePose(elevation: number) {
  const yaw = og.transform.fromHeading;
  const pitch = (angle: number) => og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, angle);
  const base = quat.multiply(yaw(0.78), quat.multiply(pitch(0.09), yaw(Math.PI / 2)));
  const rotation = quat.multiply(yaw(0.78), quat.multiply(pitch(-elevation), yaw(Math.PI / 2)));
  const turn = quat.multiply(rotation, quat.invert(base));
  const stock = { x: 0.415, y: 0.04, z: 0.011 };
  const pocket = { x: 0.045, y: -0.025, z: 0.082 };
  const grip = { x: 0.064, y: -0.07, z: 0.011 };
  const support = { x: -0.13, y: 0, z: 0.011 };
  const right = quat.multiply(yaw(0.78), pitch(Math.PI / 2));
  const left = quat.multiply(yaw(-0.87), pitch(1.36));
  const reach = { x: 0, y: 0.075, z: 0 };
  const quaternion = quat.multiply(quat.invert(right), base);
  const attachment = { position: vec3.sub(reach, vec3.applyQuaternion(grip, quaternion)), quaternion };
  const hands = ([["RightHand", grip, right, -1], ["LeftHand", support, left, 1]] as const).map(([bone, point, wrist, side]) => {
    const contact = vec3.add(pocket, vec3.applyQuaternion(vec3.sub(point, stock), rotation));
    const targetQuaternion = quat.multiply(turn, wrist);
    return { bone, side, targetQuaternion, target: vec3.sub(contact, vec3.applyQuaternion(reach, targetQuaternion)) };
  });
  return { attachment, hands };
}

function trackDrones(world: World, first: number, suppressed: number, drones: number[], dt: number) {
  let shot;
  for (let offset = 0; offset < CROWD_FROM; offset++) {
    const shooter = (first + offset) % CROWD_FROM;
    const unit = named(world, `commando-${shooter}`);
    const rifle = named(world, `commando-${shooter}/rifle`);
    const muzzle = must(og.transform.localToWorld(world, rifle, { x: -0.41, y: 0.053, z: 0.011 }));
    const rear = must(og.transform.localToWorld(world, rifle, { x: 0.415, y: 0.053, z: 0.011 }));
    const axis = vec3.normalize(vec3.sub(muzzle, rear));
    let tracking = false;
    for (const targetIdx of drones) {
      const drone = named(world, `drone-${targetIdx}`);
      const dronePos = must(world.get(drone, og.Transform)).position;
      const end = { x: dronePos.x, y: dronePos.y + 0.45, z: dronePos.z };
      if (obstruction(world, muzzle, end)) continue;
      tracking = true;
      const direction = vec3.normalize(vec3.sub(end, rear));
      const angle = Math.atan2(axis.z * direction.x - axis.x * direction.z, axis.x * direction.x + axis.z * direction.z);
      const heading = og.transform.heading(must(world.get(unit, og.Transform)).quaternion);
      const step = must(world.get(unit, og.NavAgent)).turnSpeed * dt;
      must(world.set(unit, og.Transform, { quaternion: og.transform.fromHeading(heading + Math.max(-step, Math.min(step, angle))) }));
      const elevation = Math.atan2(direction.y, Math.hypot(direction.x, direction.z));
      for (const { bone, target, targetQuaternion } of riflePose(elevation).hands) {
        must(world.set(named(world, `commando-${shooter}/${bone}`), og.IkChain, { target, targetQuaternion }));
      }
      // Gate on the completed pose, not the requested turn that animation has yet to solve.
      if (!shot && suppressed !== shooter + 1 && vec3.dot(axis, vec3.normalize(vec3.sub(end, muzzle))) >= Math.cos(Math.PI / 60)) {
        shot = { muzzle, end, targetIdx, drone, dronePos };
      }
      break;
    }
    must(world.set(unit, og.NavAgent, { faceMovement: !tracking }));
  }
  return shot;
}

function lowerRifles(world: World) {
  const pose = riflePose(-0.09);
  for (let i = 0; i < CROWD_FROM; i++) {
    must(world.set(named(world, `commando-${i}`), og.NavAgent, { faceMovement: true }));
    for (const { bone, target, targetQuaternion } of pose.hands) {
      must(world.set(named(world, `commando-${i}/${bone}`), og.IkChain, { target, targetQuaternion }));
    }
  }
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
  st.suppressedUnit = 0;
  st.suppression = 0;
  st.intercepted = 0;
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
  for (const name of TRACERS) {
    const b = named(world, name);
    must(world.set(b, og.Beam, { opacity: 0 }));
    must(world.set(b, TracerFade, { ttl: 0 }));
  }
  must(world.set(named(world, "relay-beam"), og.Beam, { opacity: 0 }));
  must(world.set(named(world, "beacon-light"), og.PointLight, { intensity: 0.006 }));
  setCameraMode(world, "pan");
  lowerRifles(world);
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
      og.IkChain,
      og.ForceField,
      og.CrowdAnimation,
      og.AnimationGraph,
      og.Beam,
      og.Vfx,
      og.ParticleSystem,
      og.PointLight,
      og.Model,
      og.AudioSource,
      og.Transform,
    ],
    access: {
      read: [og.Fluid3D, og.Collider, og.BoneAttachment, og.Parent, og.Skeleton, og.MatrixWorld],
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
    for (const name of TRACERS) {
      const b = named(world, name);
      const fade = must(world.get(b, TracerFade));
      if (fade.ttl > 0) {
        const next = Math.max(0, fade.ttl - time.scaledDt);
        must(world.set(b, TracerFade, { ttl: next }));
        must(world.set(b, og.Beam, { opacity: 0.95 * next / TRACER_LIFETIME }));
      }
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

    st.suppression = Math.max(0, st.suppression - time.scaledDt);
    if (st.suppression === 0) st.suppressedUnit = 0;
    if (engaged && !st.engaged) lowerRifles(world);
    if (st.engaged === 1 && liveDrones.length > 0) {
      st.fireTimer += time.scaledDt;
      const shot = trackDrones(world, st.shotsFired, st.suppressedUnit, liveDrones, time.scaledDt);
      if (shot && st.fireTimer >= 0.26) {
        st.fireTimer = Math.min(time.scaledDt, st.fireTimer - 0.26);
        const { muzzle, end, targetIdx, drone, dronePos } = shot;
        st.shotsFired += 1;
        const beam = named(world, "squad-tracer");
        must(world.set(beam, og.Transform, { position: muzzle }));
        must(world.set(beam, og.Beam, { end, opacity: 0.95 }));
        must(world.set(beam, TracerFade, { ttl: TRACER_LIFETIME }));
        triggerSfx(world, "sfx-rifle");
        const aim = og.transform.lookAt(muzzle, end);
        must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/muzzle")), position: muzzle, quaternion: aim, tint: FX_NIGHT, volume: 0, shake: 0, priority: 2 }));
        must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/impact")), position: end, quaternion: og.transform.lookAt(end, muzzle), tint: FX_NIGHT, mute: ["mark"], volume: 0, shake: 0, priority: 1 }));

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
          liveDrones.splice(liveDrones.indexOf(targetIdx), 1);
          st.droneMask = st.droneMask & ~(1 << targetIdx);
          og.assert.reachable("hostile drone neutralized", { drone: targetIdx, remaining: st.dronesLeft });
          if (st.dronesLeft === 0 && st.phase === "contact") {
            st.phase = "beacon";
            st.engaged = 0;
            lowerRifles(world);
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
        const positions = Array.from({ length: SQUAD_COUNT }, (_, i) => must(world.get(named(world, `commando-${i}`), og.Transform)).position);
        const victimIdx = positions.reduce((best, pos, i) => vec3.distance(pos, dronePos) < vec3.distance(positions[best]!, dronePos) ? i : best, 0);
        const victimPos = positions[victimIdx]!;
        const origin = { x: dronePos.x, y: dronePos.y + 0.3, z: dronePos.z };
        const target = { x: victimPos.x, y: victimPos.y + 0.78, z: victimPos.z };
        const cover = obstruction(world, origin, target);
        if (cover) {
          st.intercepted++;
          og.assert.reachable("cover intercepts drone fire");
        } else {
          st.suppressedUnit = victimIdx + 1;
          st.suppression = 0.7;
        }
        const eb = named(world, "enemy-tracer");
        must(world.set(eb, og.Transform, { position: origin }));
        must(world.set(eb, og.Beam, { end: cover?.point ?? target, opacity: 0.95 }));
        must(world.set(eb, TracerFade, { ttl: TRACER_LIFETIME }));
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
    shotsFired: st.shotsFired,
    intercepted: st.intercepted,
    suppressedUnit: st.suppressedUnit,
    beaconProgress: Number(st.beaconProgress.toFixed(2)),
  };
}
