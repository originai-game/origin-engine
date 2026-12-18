// Tiered Sakura Shrine mountain grounds: mossy sando walkway, Chozuya water
// pavilion, Ema wish rack, crimson Torii gate with fluttering Cloth nobori
// banners, grand stone staircase with smooth ramp collider, Kitsune guardian
// statues, Honden main hall with floating spirit seal, 3 corrupted spirit
// lanterns, lush sakura groves, mossy boulders, and layered alpine peaks.
import { og, type Material, type Vector3, type World } from "@origingame/engine";

export const LAYER_WORLD = 1;
export const LAYER_BODIES = 2;
export const LAYER_CANOPY = 4;

export interface SealLantern {
  readonly index: number;
  readonly name: string;
  readonly x: number;
  readonly y: number;
  readonly z: number;
}

export const SEAL_LANTERNS: readonly SealLantern[] = [
  { index: 0, name: "lantern-seal-0", x: -3.4, y: 0.05, z: 1.8 },
  { index: 1, name: "lantern-seal-1", x: 3.4, y: 0.05, z: 1.8 },
  { index: 2, name: "lantern-seal-2", x: -3.2, y: 2.05, z: -14.2 },
];

export const HONDEN_SEAL_POS: Vector3 = { x: 0, y: 4.35, z: -17.2 };

export function sealFocus(s: SealLantern): Vector3 {
  return { x: s.x, y: s.y + 1.5, z: s.z };
}

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function tiledMat(
  world: World,
  textureId: string,
  repeat: { x: number; y: number },
  roughness = 0.88,
  color = { r: 1, g: 1, b: 1 },
) {
  return must(og.render.standardMaterial(world, {
    map: must(og.load.texture(world, textureId)),
    mapRepeat: repeat,
    roughness,
    color,
  }));
}

function spawnBox(
  world: World,
  name: string,
  pos: Vector3,
  size: { x: number; y: number; z: number },
  material: Material,
  opts: { collide?: boolean; castShadow?: boolean; receiveShadow?: boolean } = {},
) {
  const e = must(world.spawn({ name, position: pos }));
  must(world.insert(e, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: size.x, height: size.y, depth: size.z })),
    material,
    castShadow: opts.castShadow ?? true,
    receiveShadow: opts.receiveShadow ?? true,
  }));
  if (opts.collide) {
    must(world.insert(e, og.Collider, { shape: "box", size, layers: LAYER_WORLD }));
  }
  return e;
}

function spawnBlocker(world: World, name: string, pos: Vector3, size: Vector3, layers = LAYER_WORLD) {
  const e = must(world.spawn({ name, position: pos }));
  must(world.insert(e, og.Collider, { shape: "box", size, layers }));
  return e;
}

export function buildShrineGrounds(world: World): void {
  // Warm golden-morning spring sun angled diagonally so Torii, stairs, and
  // Honden show clear cel-shaded sculptural form and welcoming shadows.
  const sun = must(world.spawn({
    name: "sun",
    quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.44, y: -0.66, z: -0.60 }),
  }));
  must(world.insert(sun, og.DirectionalLight, {
    color: { r: 1.0, g: 0.95, b: 0.89 },
    intensity: 2.3,
    castShadow: true,
    shadowDistance: 55,
  }));

  // Deep valley skirt below the mountain terrace so no world edge or void shows.
  const valleyMat = tiledMat(world, "base/textures/shrine-grass-diff", { x: 48, y: 48 }, 0.95, { r: 0.56, g: 0.72, b: 0.58 });
  const valley = must(world.spawn({ name: "valley-skirt", position: { x: 0, y: -4.2, z: -26 } }));
  must(world.insert(valley, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: 320, height: 0.5, depth: 320 })),
    material: valleyMat,
    castShadow: false,
    receiveShadow: false,
  }));

  // The lower terrace meets the retaining wall on both sides of the stair ramp.
  const lowerGrassMat = tiledMat(world, "base/textures/shrine-grass-diff", { x: 11, y: 8.4375 }, 0.9);
  spawnBox(world, "shrine-ground", { x: 0, y: -2.0, z: 2.5 }, { x: 36, y: 4.0, z: 27 }, lowerGrassMat, {
    collide: true,
    castShadow: false,
    receiveShadow: true,
  });

  // Upper Sanctum terrace (top at y = 2.0, x in [-16, 16], z in [-27, -11]).
  const upperGrassMat = tiledMat(world, "base/textures/shrine-grass-diff", { x: 10, y: 5.5 }, 0.9);
  spawnBox(world, "upper-terrace", { x: 0, y: 0.0, z: -19.0 }, { x: 32, y: 4.0, z: 16 }, upperGrassMat, {
    collide: true,
    castShadow: false,
    receiveShadow: true,
  });

  // Mossy granite flagstone walkway, circular Torii plaza, and side pads.
  const walkwayMat = tiledMat(world, "base/textures/shrine-flagstone-diff", { x: 2.2, y: 9.2 }, 0.84);
  spawnBox(world, "shrine-walkway", { x: 0, y: 0.01, z: 3.4 }, { x: 4.6, y: 0.08, z: 19.2 }, walkwayMat, {
    castShadow: false,
    receiveShadow: true,
  });

  const curbMat = tiledMat(world, "base/textures/shrine-wall-diff", { x: 0.6, y: 9 }, 0.86, { r: 0.86, g: 0.85, b: 0.82 });
  spawnBox(world, "curb-left", { x: -2.44, y: 0.06, z: 5.6 }, { x: 0.28, y: 0.14, z: 14.4 }, curbMat, { castShadow: false });
  spawnBox(world, "curb-right", { x: 2.44, y: 0.06, z: 5.6 }, { x: 0.28, y: 0.14, z: 14.4 }, curbMat, { castShadow: false });

  const plazaMat = tiledMat(world, "base/textures/shrine-flagstone-diff", { x: 3.4, y: 3.4 }, 0.84);
  const plaza = must(world.spawn({ name: "shrine-dais", position: { x: 0, y: 0.02, z: -2.5 } }));
  must(world.insert(plaza, og.Mesh, {
    geometry: must(og.render.cylinderGeometry(world, { radiusTop: 3.5, radiusBottom: 3.7, height: 0.08, radialSegments: 28 })),
    material: plazaMat,
    castShadow: false,
    receiveShadow: true,
  }));

  const padMat = tiledMat(world, "base/textures/shrine-flagstone-diff", { x: 2.0, y: 2.0 }, 0.84);
  spawnBox(world, "chozuya-pad", { x: -6.4, y: 0.01, z: 1.8 }, { x: 4.6, y: 0.08, z: 4.4 }, padMat, { castShadow: false });
  spawnBox(world, "ema-pad", { x: 6.2, y: 0.01, z: 2.0 }, { x: 4.2, y: 0.08, z: 3.6 }, padMat, { castShadow: false });
  // Stepping stones linking walkway to Chozuya and Ema pads.
  for (const [name, x, z] of [
    ["step-west-0", -3.1, 1.8],
    ["step-west-1", -3.9, 1.8],
    ["step-east-0", 3.1, 2.0],
    ["step-east-1", 3.9, 2.0],
  ] as const) {
    spawnBox(world, name, { x, y: 0.015, z }, { x: 0.65, y: 0.07, z: 0.85 }, padMat, { castShadow: false });
  }

  // Upper sanctum flagstone forecourt.
  const upperCourtMat = tiledMat(world, "base/textures/shrine-flagstone-diff", { x: 5.5, y: 5.5 }, 0.84);
  spawnBox(world, "upper-forecourt", { x: 0, y: 2.01, z: -16.4 }, { x: 11.2, y: 0.08, z: 11.2 }, upperCourtMat, {
    castShadow: false,
    receiveShadow: true,
  });

  // Grand Stone Staircase (z = -6.0 -> -11.0, rising y = 0.0 -> 2.0, width 5.4 m).
  const stepMat = tiledMat(world, "base/textures/shrine-wall-diff", { x: 2.8, y: 0.45 }, 0.84, { r: 0.94, g: 0.92, b: 0.88 });
  const stepCount = 10;
  for (let i = 0; i < stepCount; i++) {
    const rise = 0.2;
    const h = (i + 1) * rise;
    spawnBox(
      world,
      `stair-step-${i}`,
      { x: 0, y: h * 0.5, z: -6.25 - i * 0.5 },
      { x: 5.4, y: h, z: 0.54 },
      stepMat,
      { castShadow: true, receiveShadow: true },
    );
  }
  // Smooth sloped collider ramp aligned to top of steps so traversal is jitter-free.
  const slope = Math.atan2(2.0, 5.0);
  const rampLen = Math.hypot(5.0, 2.0);
  const rampThick = 0.4;
  const ramp = must(world.spawn({
    name: "stair-ramp",
    position: {
      x: 0,
      y: 1.03 - (rampThick * 0.5) * Math.cos(slope),
      z: -8.5 - (rampThick * 0.5) * Math.sin(slope),
    },
    quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, slope),
  }));
  must(world.insert(ramp, og.Collider, {
    shape: "box",
    size: { x: 5.4, y: rampThick, z: rampLen + 0.3 },
    layers: LAYER_WORLD,
  }));

  // Stone stair cheek balustrades & upper terrace retaining walls.
  const wallStoneMat = tiledMat(world, "base/textures/shrine-wall-diff", { x: 4.5, y: 1.2 }, 0.88);
  const capMat = must(og.render.standardMaterial(world, { color: { r: 0.22, g: 0.25, b: 0.31 }, roughness: 0.68 }));
  const cheekMat = tiledMat(world, "base/textures/shrine-wall-diff", { x: 2.4, y: 1.0 }, 0.86);
  for (const side of [-1, 1] as const) {
    const tag = side < 0 ? "left" : "right";
    spawnBox(world, `stair-cheek-${tag}`, { x: side * 2.98, y: 1.15, z: -8.5 }, { x: 0.56, y: 2.3, z: 5.4 }, cheekMat, { collide: true });
    spawnBox(world, `stair-cap-${tag}`, { x: side * 2.98, y: 2.34, z: -8.5 }, { x: 0.72, y: 0.14, z: 5.6 }, capMat);
    spawnBox(world, `retain-${tag}`, { x: side * 9.5, y: 1.0, z: -11.0 }, { x: 12.6, y: 2.15, z: 0.9 }, wallStoneMat, { collide: true });
    spawnBox(world, `retain-cap-${tag}`, { x: side * 9.5, y: 2.12, z: -11.0 }, { x: 12.8, y: 0.16, z: 1.1 }, capMat);
  }

  // Low traditional tsukiji-bei courtyard garden walls (low at ~1.05 m so alpine vista shines above).
  const plasterMat = tiledMat(world, "base/textures/village-plaster-diff", { x: 7, y: 0.6 }, 0.86, { r: 0.94, g: 0.91, b: 0.84 });
  const cedarMat = tiledMat(world, "base/textures/planks-diff", { x: 1, y: 2 }, 0.78, { r: 0.56, g: 0.38, b: 0.26 });
  const lowWallStoneMat = tiledMat(world, "base/textures/shrine-wall-diff", { x: 8, y: 0.45 }, 0.88);
  for (const side of [-1, 1] as const) {
    const tag = side < 0 ? "west" : "east";
    spawnBox(world, `garden-plinth-${tag}`, { x: side * 14.5, y: 0.21, z: 1.5 }, { x: 0.65, y: 0.42, z: 25.0 }, lowWallStoneMat);
    spawnBox(world, `garden-plaster-${tag}`, { x: side * 14.5, y: 0.68, z: 1.5 }, { x: 0.46, y: 0.54, z: 25.0 }, plasterMat);
    spawnBox(world, `garden-cap-${tag}`, { x: side * 14.5, y: 1.02, z: 1.5 }, { x: 0.76, y: 0.16, z: 25.2 }, capMat);
    spawnBlocker(world, `bounds-${tag}`, { x: side * 14.5, y: 2.0, z: 1.5 }, { x: 0.8, y: 4.0, z: 25.5 });
    for (let z = -7.5; z <= 12.5; z += 5.0) {
      spawnBox(world, `garden-post-${tag}-${z}`, { x: side * 14.5, y: 0.55, z }, { x: 0.58, y: 1.0, z: 0.24 }, cedarMat);
    }
    // Upper terrace side boundary curbs & colliders.
    spawnBox(world, `upper-plinth-${tag}`, { x: side * 14.5, y: 2.22, z: -18.8 }, { x: 0.65, y: 0.44, z: 15.6 }, lowWallStoneMat);
    spawnBox(world, `upper-cap-${tag}`, { x: side * 14.5, y: 2.50, z: -18.8 }, { x: 0.78, y: 0.14, z: 15.8 }, capMat);
    spawnBlocker(world, `upper-bounds-${tag}`, { x: side * 14.5, y: 4.0, z: -18.8 }, { x: 0.8, y: 4.0, z: 16.0 });
  }
  // South & north invisible outer bounds.
  spawnBlocker(world, "bounds-south", { x: 0, y: 1.5, z: 13.6 }, { x: 30, y: 3.5, z: 0.8 });
  spawnBlocker(world, "bounds-north", { x: 0, y: 4.0, z: -26.2 }, { x: 30, y: 4.5, z: 0.8 });

  // Monumental crimson Torii gate framing the approach.
  const torii = must(og.load.gltf(world, "base/models/torii"));
  must(world.instantiate(torii, { name: "torii-gate", position: { x: 0, y: 0.05, z: -2.5 } }));
  spawnBlocker(world, "torii-pillar-l", { x: -1.75, y: 2.5, z: -2.5 }, { x: 0.6, y: 5.0, z: 0.6 });
  spawnBlocker(world, "torii-pillar-r", { x: 1.75, y: 2.5, z: -2.5 }, { x: 0.6, y: 5.0, z: 0.6 });

  // Authentic fluttering vermilion Cloth nobori shrine banners on dedicated cedar poles.
  const clothMat = must(og.render.standardMaterial(world, {
    color: { r: 0.86, g: 0.16, b: 0.22 },
    roughness: 0.68,
    side: "double",
  }));
  for (const side of [-1, 1] as const) {
    const tag = side < 0 ? "l" : "r";
    const px = side * 4.25;
    const pz = -2.25;
    const pole = must(world.spawn({ name: `nobori-pole-${tag}`, position: { x: px, y: 1.8, z: pz } }));
    must(world.insert(pole, og.Mesh, {
      geometry: must(og.render.cylinderGeometry(world, { radiusTop: 0.045, radiusBottom: 0.06, height: 3.6, radialSegments: 10 })),
      material: cedarMat,
    }));
    const armX = px + side * 0.28;
    spawnBox(world, `nobori-arm-${tag}`, { x: armX, y: 3.48, z: pz }, { x: 0.68, y: 0.06, z: 0.06 }, cedarMat);
    const cloth = must(world.spawn({
      name: `shrine-banner-${tag}`,
      position: { x: px + (side < 0 ? -0.55 : 0.08), y: 3.42, z: pz },
    }));
    must(world.insert(cloth, og.Cloth, {
      columns: 6,
      rows: 14,
      spacing: 0.095,
      pins: 1,
      stiffness: 80000,
      bending: 0.02,
      damping: 0.92,
      drag: 0.2,
      wind: { x: 1.8, y: 0.15, z: 0.65 },
      gust: 0.7,
      material: clothMat,
    }));
  }
  const breeze = must(world.spawn({ name: "wind-motor", position: { x: -6.0, y: 2.8, z: -2.5 } }));
  must(world.insert(breeze, og.WindMotor, { kind: "directional", radius: 16, strength: 7.2 }));

  // Chozuya water purification pavilion (west court) and Ema wish plaque rack (east court).
  const chozuya = must(og.load.gltf(world, "base/models/chozuya"));
  must(world.instantiate(chozuya, {
    name: "chozuya",
    position: { x: -6.5, y: 0.05, z: 1.8 },
    quaternion: og.transform.fromHeading(Math.PI * 0.5),
  }));
  spawnBlocker(world, "chozuya-col", { x: -6.5, y: 1.4, z: 1.8 }, { x: 2.8, y: 2.8, z: 2.8 });

  const emaRack = must(og.load.gltf(world, "base/models/ema-rack"));
  must(world.instantiate(emaRack, {
    name: "ema-rack",
    position: { x: 6.3, y: 0.05, z: 2.0 },
    quaternion: og.transform.fromHeading(-Math.PI * 0.5),
  }));
  spawnBlocker(world, "ema-col", { x: 6.3, y: 1.2, z: 2.0 }, { x: 1.2, y: 2.4, z: 2.8 });

  // Paired Inari Kitsune guardian statues flanking the stair landing.
  const kitsune = must(og.load.gltf(world, "base/models/kitsune-statue"));
  must(world.instantiate(kitsune, {
    name: "kitsune-left",
    position: { x: -3.7, y: 2.05, z: -11.7 },
    quaternion: og.transform.fromHeading(0.45),
  }));
  must(world.instantiate(kitsune, {
    name: "kitsune-right",
    position: { x: 3.7, y: 2.05, z: -11.7 },
    quaternion: og.transform.fromHeading(-0.45),
  }));
  spawnBlocker(world, "kitsune-col-l", { x: -3.7, y: 3.0, z: -11.7 }, { x: 1.1, y: 2.0, z: 1.1 });
  spawnBlocker(world, "kitsune-col-r", { x: 3.7, y: 3.0, z: -11.7 }, { x: 1.1, y: 2.0, z: 1.1 });

  // Grand Honden shrine main hall on the upper sanctum terrace.
  const honden = must(og.load.gltf(world, "base/models/honden"));
  must(world.instantiate(honden, {
    name: "honden",
    position: { x: 0, y: 2.05, z: -22.2 },
    quaternion: og.transform.fromHeading(0),
  }));
  spawnBlocker(world, "honden-col", { x: 0, y: 5.5, z: -22.4 }, { x: 9.2, y: 7.0, z: 6.6 });

  const hondenLight = must(world.spawn({ name: "honden-light", position: { x: 0, y: 4.1, z: -18.2 } }));
  must(world.insert(hondenLight, og.PointLight, {
    color: { r: 1.0, g: 0.78, b: 0.44 },
    intensity: 10,
    distance: 16,
  }));

  // Floating Honden Spirit Seal emblem (dissolves when all 3 lanterns are cleansed).
  const sealMat = must(og.render.standardMaterial(world, {
    color: { r: 0.85, g: 0.42, b: 1.0 },
    emissive: { r: 0.95, g: 0.35, b: 1.2 },
    emissiveIntensity: 2.4,
    roughness: 0.25,
  }));
  const hondenSeal = must(world.spawn({ name: "honden-seal", position: HONDEN_SEAL_POS }));
  must(world.insert(hondenSeal, og.Mesh, {
    geometry: must(og.render.torusGeometry(world, { radius: 0.82, tube: 0.065, radialSegments: 12, tubularSegments: 32 })),
    material: sealMat,
    castShadow: false,
    receiveShadow: false,
  }));
  const sealBurstHonden = must(world.spawn({ name: "honden-burst", position: HONDEN_SEAL_POS }));
  must(world.insert(sealBurstHonden, og.ParticleSystem, {
    emitter: must(og.load.emitter(world, "base/fx/cleanse-burst")),
    seed: 99,
    startTick: 4294967295,
    stopTick: 0,
    visible: false,
  }));

  // 3 Corrupted Spirit Lanterns (gameplay targets) + decorative lit lanterns.
  const lanternModel = must(og.load.gltf(world, "base/models/stone-lantern"));
  const corruptWisp = must(og.load.emitter(world, "base/fx/corrupt-wisp"));
  const cleanseBurst = must(og.load.emitter(world, "base/fx/cleanse-burst"));

  for (const s of SEAL_LANTERNS) {
    must(world.instantiate(lanternModel, { name: s.name, position: { x: s.x, y: s.y, z: s.z } }));
    const col = must(world.spawn({ name: `seal-col-${s.index}`, position: { x: s.x, y: s.y + 0.95, z: s.z } }));
    must(world.insert(col, og.Collider, { shape: "cylinder", radius: 0.42, height: 1.9, layers: LAYER_WORLD }));

    const focus = sealFocus(s);
    const light = must(world.spawn({ name: `seal-light-${s.index}`, position: focus }));
    must(world.insert(light, og.PointLight, {
      color: { r: 0.68, g: 0.26, b: 1.0 },
      intensity: 13,
      distance: 11,
    }));

    const wisp = must(world.spawn({ name: `seal-wisp-${s.index}`, position: focus }));
    must(world.insert(wisp, og.ParticleSystem, {
      emitter: corruptWisp,
      seed: 41 + s.index * 17,
      startTick: 0,
      stopTick: 0,
      visible: true,
    }));

    const burst = must(world.spawn({ name: `seal-burst-${s.index}`, position: focus }));
    must(world.insert(burst, og.ParticleSystem, {
      emitter: cleanseBurst,
      seed: 71 + s.index * 13,
      startTick: 4294967295,
      stopTick: 0,
      visible: false,
    }));

    // Overhead purification tether from lantern crown to Honden Spirit Seal (hidden until cleansed).
    const tether = must(world.spawn({ name: `seal-tether-${s.index}`, position: focus }));
    must(world.insert(tether, og.Beam, {
      end: HONDEN_SEAL_POS,
      width: 0.065,
      color: { r: 12, g: 6.5, b: 8.5 },
      opacity: 0,
      segments: 14,
      jitter: 0.05,
      seed: 23 + s.index * 11,
      look: "emissive",
    }));
  }

  const decoLanterns: ReadonlyArray<readonly [number, number, number]> = [
    [-3.3, 0.05, 7.6],
    [3.3, 0.05, 7.6],
    [-3.5, 0.05, -5.5],
    [3.5, 0.05, -5.5],
    [3.2, 2.05, -14.2],
  ];
  for (let i = 0; i < decoLanterns.length; i++) {
    const [x, y, z] = decoLanterns[i]!;
    must(world.instantiate(lanternModel, { name: `lantern-deco-${i}`, position: { x, y, z } }));
    const glow = must(world.spawn({ name: `lantern-deco-light-${i}`, position: { x, y: y + 1.45, z } }));
    must(world.insert(glow, og.PointLight, {
      color: { r: 1.0, g: 0.74, b: 0.38 },
      intensity: 8,
      distance: 9,
    }));
  }

  // Lush gnarled sakura cherry blossom grove framing approach, Torii, stairs, and Honden.
  const sakura = must(og.load.gltf(world, "base/models/sakura-bloom"));
  const trees: ReadonlyArray<readonly [number, number, number, number, number]> = [
    [-7.6, 0, -4.4, 1.15, 0.3],
    [7.8, 0, -4.2, 1.12, 2.1],
    [-9.8, 0, 5.8, 1.08, 4.0],
    [9.6, 0, 6.2, 1.05, 1.2],
    [-11.8, 0, -1.6, 1.18, 5.1],
    [11.6, 0, -1.2, 1.14, 3.4],
    [-8.6, 2.0, -15.6, 1.22, 0.8],
    [8.8, 2.0, -15.8, 1.20, 2.9],
    [-11.4, 2.0, -22.2, 1.32, 4.4],
    [11.6, 2.0, -22.0, 1.28, 1.7],
    [-17.5, -1.5, -14.0, 1.45, 0.6],
    [17.8, -1.5, -13.5, 1.42, 3.8],
  ];
  for (let i = 0; i < trees.length; i++) {
    const [x, y, z, s, yaw] = trees[i]!;
    must(world.instantiate(sakura, {
      name: `sakura-${i}`,
      position: { x, y, z },
      quaternion: og.transform.fromHeading(yaw),
      scale: { x: s, y: s, z: s },
    }));
    // The camera arm should slide under the canopy while the hero walks below it.
    spawnBlocker(world, `trunk-${i}`, { x, y: y + 1.2 * s, z }, { x: 0.8 * s, y: 2.4 * s, z: 0.8 * s });
    const crownBase = 2.1;
    const crownHeight = 6.8 * s - crownBase;
    spawnBlocker(world, `canopy-${i}`, { x, y: y + crownBase + crownHeight / 2, z }, { x: 8 * s, y: crownHeight, z: 8 * s }, LAYER_CANOPY);
  }

  // Natural mossy granite boulder clusters along walls, stair flanks, and shrine edges.
  const mossRock = must(og.load.gltf(world, "base/models/moss-rock"));
  const rocks: ReadonlyArray<readonly [number, number, number, number, number]> = [
    [-5.4, 0, -5.8, 0.95, 0.4],
    [5.5, 0, -5.9, 1.0, 2.4],
    [-10.8, 0, 2.2, 1.25, 1.1],
    [10.6, 0, 2.8, 1.18, 3.9],
    [-7.8, 0, 8.8, 1.1, 5.2],
    [8.2, 0, 8.4, 1.05, 0.9],
    [-7.0, 2.0, -12.6, 0.95, 2.7],
    [7.2, 2.0, -12.8, 0.92, 4.8],
    [-10.2, 2.0, -19.2, 1.35, 1.6],
    [10.4, 2.0, -19.0, 1.3, 3.2],
  ];
  for (let i = 0; i < rocks.length; i++) {
    const [x, y, z, s, yaw] = rocks[i]!;
    must(world.instantiate(mossRock, {
      name: `moss-rock-${i}`,
      position: { x, y, z },
      quaternion: og.transform.fromHeading(yaw),
      scale: { x: s, y: s, z: s },
    }));
  }

  // Layered distant alpine mountain peaks rising into the spring mist well behind the Honden.
  const peak = must(og.load.gltf(world, "base/models/mountain-peak"));
  const peaks: ReadonlyArray<readonly [number, number, number, number, number, number]> = [
    [0, -13.0, -118, 2.75, 2.55, 0.15],
    [-58, -12.5, -108, 2.35, 2.15, 1.2],
    [60, -12.5, -106, 2.4, 2.2, -1.0],
    [-104, -11.5, -88, 2.15, 1.9, 2.3],
    [106, -11.5, -86, 2.15, 1.95, 0.8],
    [-36, -12.0, -86, 1.65, 1.5, -0.5],
    [38, -12.0, -84, 1.7, 1.55, 2.0],
    [-96, -11.0, -48, 1.85, 1.6, 1.6],
  ];
  for (let i = 0; i < peaks.length; i++) {
    const [x, y, z, sx, sy, yaw] = peaks[i]!;
    const p = must(world.instantiate(peak, {
      name: `mountain-peak-${i}`,
      position: { x, y, z },
      quaternion: og.transform.fromHeading(yaw),
      scale: { x: sx, y: sy, z: sx },
    }));
    must(world.set(p, og.Model, { castShadow: false, receiveShadow: false }));
  }

  // Drifting sakura petals across lower court, Torii stairs, and upper sanctum.
  const petals = must(og.load.emitter(world, "base/fx/petals"));
  for (const [i, pos] of [
    [0, { x: 0, y: 5.2, z: 1.5 }],
    [1, { x: 0, y: 6.2, z: -7.5 }],
    [2, { x: 0, y: 7.4, z: -16.5 }],
  ] as const) {
    const fx = must(world.spawn({ name: `sakura-petals-${i}`, position: pos }));
    must(world.insert(fx, og.ParticleSystem, { emitter: petals, seed: 31 + i * 19, startTick: 0, stopTick: 0, visible: true }));
  }
}
