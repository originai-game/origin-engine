// The keep's courtyard: flagstones inside four fortified walls with corner
// bastions, pilasters, weathered columns, flaming braziers, an open north
// Ash Gate with a rising iron portcullis, and a causeway leading toward
// towering silhouetted gothic citadel spires under an ash-dusk sky.
// content/nav/courtyard.ts bakes the arena solids into the revenant's navmesh.
import { og, type Entity, type Vector3, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** Collision layers. */
export const LAYER_WORLD = 1;
export const LAYER_BODIES = 2;
export const LAYER_RAGDOLLS = 4;
export const LAYER_PROPS = 8;

/** Surface tags (og.Collider.surfaceTag) an og.ContactResponse answers for. */
export const SURFACE_STONE = 1;
export const SURFACE_WOOD = 2;

/** Where the corner columns and braziers stand (x, z). */
export const COLUMNS: readonly (readonly [number, number])[] = [[-9.2, -9.2], [9.2, -9.2], [-9.2, 9.2], [9.2, 9.2]];
export const BRAZIERS: readonly (readonly [number, number])[] = [[-8, -8], [8, -8], [-8, 8], [8, 8]];

export function stoneMaps(world: World, prefix: "flagstone" | "stone-brick", tile: { x: number; y: number }) {
  const map = must(og.load.texture(world, `base/textures/${prefix}-diff`));
  const normalMap = must(og.load.texture(world, `base/textures/${prefix}-nor`));
  const arm = must(og.load.texture(world, `base/textures/${prefix}-arm`));
  return {
    roughness: 1,
    metalness: 1,
    map,
    normalMap,
    roughnessMap: arm,
    aoMap: arm,
    metalnessMap: arm,
    mapRepeat: tile,
    normalMapRepeat: tile,
    aoMapRepeat: tile,
    metalnessMapRepeat: tile,
  };
}

export function buildCourtyard(world: World): void {
  // A blade rings off stone in sparks and splinters wood, and both carry to the revenant's ears.
  const answer = (name: string, surfaceTag: number, vfx: string, sound: string, loudness: number) => {
    const e = must(world.spawn({ name, bare: true }));
    must(world.insert(e, og.AudioEvent, { sounds: [must(og.load.sound(world, `base/sounds/${sound}`))], volume: 0.6 }));
    must(world.insert(e, og.ContactResponse, { kind: "strike", surfaceTag, vfx: must(og.load.vfx(world, `base/vfx/cinematic-realism/${vfx}`)), scale: { x: 0.6, y: 0.6 }, loudness: { x: loudness, y: loudness } }));
  };
  answer("strike/stone", SURFACE_STONE, "impact", "hit-armor", 1.2);
  answer("strike/wood", SURFACE_WOOD, "impact-wood", "hit-heavy", 0.8);

  const floorMat = must(og.render.standardMaterial(world, {
    ...stoneMaps(world, "flagstone", { x: 9, y: 9 }),
    color: { r: 0.66, g: 0.62, b: 0.58 },
    normalScale: { x: 1.4, y: 1.4 },
    stochastic: 1,
  }));
  const floor = must(world.spawn({ name: "courtyard-floor", position: { x: 0, y: -0.25, z: 0 } }));
  must(world.insert(floor, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 26, height: 0.5, depth: 26 })), material: floorMat, receiveShadow: true, castShadow: false }));
  must(world.insert(floor, og.Collider, { shape: "box", size: { x: 26, y: 0.5, z: 26 }, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));

  const trimMat = must(og.render.standardMaterial(world, {
    ...stoneMaps(world, "stone-brick", { x: 2, y: 1 }),
    color: { r: 0.56, g: 0.52, b: 0.49 },
    normalScale: { x: 1.3, y: 1.3 },
    grime: 1,
    grimeColor: { r: 0.04, g: 0.038, b: 0.035 },
    grimeHeight: 1.4,
    stains: 0.55,
  }));
  const ironMat = must(og.render.standardMaterial(world, {
    color: { r: 0.14, g: 0.14, b: 0.16 },
    metalness: 0.85,
    roughness: 0.42,
  }));

  // The keep's stone kit (walls, gate, towers, pilasters and columns share one ashlar atlas),
  // darkened to the soot of the ash dusk.
  const SOOT = { r: 0.5, g: 0.47, b: 0.45 };
  const kit = (asset: string, name: string, x: number, z: number, heading: number): Entity => {
    const e = must(world.instantiate(must(og.load.gltf(world, asset)), { name, position: { x, y: 0, z }, quaternion: og.transform.fromHeading(heading) }));
    must(world.set(e, og.Model, { tint: SOOT }));
    return e;
  };

  // Four walls of 26 m, each drawn as kit segments facing the yard. The north wall holds the open
  // Ash Gate (clear 3.8 m, x in [-1.9, +1.9]) with a half segment and a whole one on either side.
  const SEGMENT = 6.5;
  for (const [side, heading] of [["south", Math.PI], ["west", Math.PI / 2], ["east", -Math.PI / 2]] as const) {
    for (let i = 0; i < 4; i++) {
      const along = (i - 1.5) * SEGMENT;
      const [x, z] = side === "south" ? [along, 12.6] : side === "west" ? [-12.6, along] : [12.6, along];
      kit("base/models/castle-wall", `wall-${side}/segment-${i}`, x, z, heading);
    }
  }
  kit("base/models/castle-gate", "wall-north/gate", 0, -12.6, 0);
  for (const side of [-1, 1]) {
    kit("base/models/castle-wall-half", `wall-north/half-${side < 0 ? "west" : "east"}`, side * 4.875, -12.6, 0);
    kit("base/models/castle-wall", `wall-north/segment-${side < 0 ? "west" : "east"}`, side * 9.75, -12.6, 0);
  }
  // What the walls stop: one box a side, the north in two around the gate.
  const walls: readonly { name: string; pos: Vector3; size: Vector3 }[] = [
    { name: "wall-north-west", pos: { x: -7.45, y: 2.25, z: -12.6 }, size: { x: 11.1, y: 4.5, z: 1.2 } },
    { name: "wall-north-east", pos: { x: 7.45, y: 2.25, z: -12.6 }, size: { x: 11.1, y: 4.5, z: 1.2 } },
    { name: "wall-south", pos: { x: 0, y: 2.25, z: 12.6 }, size: { x: 26, y: 4.5, z: 1.2 } },
    { name: "wall-west", pos: { x: -12.6, y: 2.25, z: 0 }, size: { x: 1.2, y: 4.5, z: 26 } },
    { name: "wall-east", pos: { x: 12.6, y: 2.25, z: 0 }, size: { x: 1.2, y: 4.5, z: 26 } },
  ];
  for (const w of walls) {
    const e = must(world.spawn({ name: w.name, position: w.pos }));
    must(world.insert(e, og.Collider, { shape: "box", size: w.size, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));
  }

  // Pilasters along the walls (clear of banners, lanterns and the east-wall swing test), each facing the yard.
  const pilasters: readonly (readonly [number, number, number])[] = [
    [-7.6, -12.02, 0], [7.6, -12.02, 0],
    [-6.0, 12.02, Math.PI], [0, 12.02, Math.PI], [6.0, 12.02, Math.PI],
    [-12.02, -7.2, Math.PI / 2], [-12.02, 1.8, Math.PI / 2], [-12.02, 7.2, Math.PI / 2],
    [12.02, -7.2, -Math.PI / 2], [12.02, 1.8, -Math.PI / 2], [12.02, 7.2, -Math.PI / 2],
  ];
  for (const [i, [x, z, heading]] of pilasters.entries()) kit("base/models/castle-pilaster", `pilaster-${i}`, x, z, heading);

  // Four corner towers over the wall ends.
  const bastions: readonly (readonly [number, number, number])[] = [[-12.9, -12.9, 0], [12.9, -12.9, 0], [-12.9, 12.9, Math.PI], [12.9, 12.9, Math.PI]];
  for (const [i, [x, z, heading]] of bastions.entries()) kit("base/models/castle-tower", `bastion-${i}`, x, z, heading);

  // Corner stone columns, 4.8 m on their own bases.
  for (const [i, [x, z]] of COLUMNS.entries()) {
    const col = kit("base/models/column", `column-${i}`, x, z, 0);
    must(world.insert(col, og.Collider, { shape: "cylinder", radius: 0.65, height: 4.5, offset: { x: 0, y: 2.25, z: 0 }, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));
  }

  // Flaming courtyard braziers (height 1.45 m, flames seated in the bowls).
  const brazier = must(og.load.gltf(world, "base/models/brazier"));
  const fire = must(og.load.vfx(world, "base/vfx/cinematic-realism/campfire"));
  for (const [i, [x, z]] of BRAZIERS.entries()) {
    must(world.instantiate(brazier, { name: `brazier-${i}`, position: { x, y: 0, z } }));
    const flame = must(world.spawn({ name: `brazier-light-${i}`, position: { x, y: 1.52, z } }));
    must(world.insert(flame, og.PointLight, { color: { r: 1, g: 0.56, b: 0.24 }, intensity: 12, distance: 14, radius: 0.25, castShadow: i < 2 }));
    must(world.insert(flame, og.Vfx, { asset: fire, scale: 0.55, seed: i + 1, startTick: world.tick, despawn: false }));
  }

  // Low fog over the flagstones.
  const fog = must(world.spawn({ name: "ground-fog", position: { x: 0, y: 0.05, z: 0 } }));
  must(world.insert(fog, og.Vfx, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/ground-fog")), scale: 2.2, seed: 7, startTick: world.tick, despawn: false }));

  // The Ash Gate framing the open north passage, its rising iron portcullis, and its glow.
  const arch = must(og.load.gltf(world, "base/models/gothic-arch"));
  must(world.instantiate(arch, { name: "ash-gate-arch", position: { x: 0, y: 0, z: -12.1 }, scale: { x: 1.25, y: 1, z: 1.1 } }));
  const glow = must(world.spawn({ name: "ash-gate-glow", position: { x: 0, y: 3.1, z: -10.5 } }));
  must(world.insert(glow, og.PointLight, { color: { r: 1, g: 0.48, b: 0.2 }, intensity: 18, distance: 14, radius: 0.4, castShadow: false }));

  const portcullis = must(world.spawn({ name: "gate-portcullis", position: { x: 0, y: 0, z: -12.1 } }));
  const vBarGeo = must(og.render.boxGeometry(world, { width: 0.09, height: 4.2, depth: 0.09 }));
  const hBarGeo = must(og.render.boxGeometry(world, { width: 3.7, height: 0.11, depth: 0.12 }));
  for (let i = 0; i < 7; i++) {
    const x = -1.5 + i * 0.5;
    const bar = must(world.spawn({ name: `portcullis-v-${i}`, parent: portcullis, position: { x, y: 2.1, z: 0 } }));
    must(world.insert(bar, og.Mesh, { geometry: vBarGeo, material: ironMat, castShadow: true, receiveShadow: true }));
  }
  for (const [i, y] of [0.55, 1.55, 2.55, 3.55].entries()) {
    const bar = must(world.spawn({ name: `portcullis-h-${i}`, parent: portcullis, position: { x: 0, y, z: 0 } }));
    must(world.insert(bar, og.Mesh, { geometry: hBarGeo, material: ironMat, castShadow: true, receiveShadow: true }));
  }
  const blocker = must(world.spawn({ name: "gate-portcullis-blocker", position: { x: 0, y: 2.1, z: -12.1 } }));
  must(world.insert(blocker, og.RigidBody, { kind: "fixed" }));
  must(world.insert(blocker, og.Collider, { shape: "box", size: { x: 3.8, y: 4.2, z: 0.4 }, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));

  // War banners flanking the gate and on the side walls (pivot at the foot, 4.1 m high).
  const banner = must(og.load.gltf(world, "base/models/war-banner"));
  const banners = [[-5.2, -11.45, 0], [5.2, -11.45, 0], [-11.45, -3.4, 0.5], [11.45, -3.4, -0.5]] as const;
  for (const [i, [x, z, turns]] of banners.entries()) {
    must(world.instantiate(banner, { name: `war-banner-${i}`, position: { x, y: 0, z }, quaternion: og.transform.fromHeading(turns * Math.PI) }));
  }

  // Weathered stone rubble tucked along outer wall edges and the causeway, clear of the duel lane.
  const rubble = must(og.load.gltf(world, "base/models/rubble"));
  const rubbles: readonly (readonly [number, number, number, number])[] = [
    [-10.8, 2.2, 0.4, 0.9],
    [10.8, 2.6, -1.1, 0.85],
    [-6.6, 11.0, 2.1, 1.0],
    [6.9, 11.0, -0.6, 0.95],
    [-3.1, -16.2, 0.8, 1.05],
    [3.1, -21.5, -1.7, 1.15],
  ];
  for (const [i, [x, z, heading, scale]] of rubbles.entries()) {
    must(world.instantiate(rubble, { name: `rubble-${i}`, position: { x, y: 0, z }, quaternion: og.transform.fromHeading(heading), scale: { x: scale, y: scale, z: scale } }));
  }

  // Outer Ash Causeway beyond the north gate leading toward the inner keep.
  const causewayMat = must(og.render.standardMaterial(world, {
    ...stoneMaps(world, "flagstone", { x: 3, y: 15 }),
    color: { r: 0.56, g: 0.53, b: 0.52 },
    normalScale: { x: 1.35, y: 1.35 },
    stochastic: 1,
  }));
  const causeway = must(world.spawn({ name: "causeway-floor", position: { x: 0, y: -0.25, z: -33 } }));
  must(world.insert(causeway, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 7.6, height: 0.5, depth: 40 })), material: causewayMat, receiveShadow: true, castShadow: false }));
  must(world.insert(causeway, og.Collider, { shape: "box", size: { x: 7.6, y: 0.5, z: 40 }, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));

  const parapetGeo = must(og.render.boxGeometry(world, { width: 0.7, height: 1.15, depth: 40 }));
  for (const [i, x] of [-3.8, 3.8].entries()) {
    const p = must(world.spawn({ name: `causeway-parapet-${i}`, position: { x, y: 0.575, z: -33 } }));
    must(world.insert(p, og.Mesh, { geometry: parapetGeo, material: trimMat, castShadow: true, receiveShadow: true }));
    must(world.insert(p, og.Collider, { shape: "box", size: { x: 0.7, y: 1.15, z: 40 }, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));
  }
  const causewayMerlonGeo = must(og.render.boxGeometry(world, { width: 0.75, height: 0.6, depth: 0.9 }));
  let cm = 0;
  for (let z = -15.5; z >= -46; z -= 3.8) {
    for (const x of [-3.8, 3.8]) {
      const m = must(world.spawn({ name: `causeway-merlon-${cm++}`, position: { x, y: 1.42, z } }));
      must(world.insert(m, og.Mesh, { geometry: causewayMerlonGeo, material: trimMat, castShadow: true, receiveShadow: true }));
    }
  }
  for (const [i, [x, z]] of [[-2.9, -17.5], [2.9, -17.5], [-2.9, -27.5], [2.9, -27.5]].entries()) {
    must(world.instantiate(brazier, { name: `causeway-brazier-${i}`, position: { x, y: 0, z } }));
    const flame = must(world.spawn({ name: `causeway-flame-${i}`, position: { x, y: 1.52, z } }));
    must(world.insert(flame, og.PointLight, { color: { r: 1, g: 0.52, b: 0.2 }, intensity: 14, distance: 12, radius: 0.25, castShadow: false }));
    must(world.insert(flame, og.Vfx, { asset: fire, scale: 0.5, seed: 20 + i, startTick: world.tick, despawn: false }));
  }
  must(world.instantiate(arch, { name: "causeway-arch", position: { x: 0, y: 0, z: -24.5 }, scale: { x: 1.4, y: 1.2, z: 1.2 } }));

  // Towering gothic keep citadel spires rising beyond the Ash Gate and flanking the horizon.
  const spire = must(og.load.gltf(world, "base/models/keep-spire"));
  const spires: readonly { name: string; pos: Vector3; scale: number; heading: number }[] = [
    { name: "keep-spire", pos: { x: 0, y: -2.5, z: -52 }, scale: 1.15, heading: 0.12 },
    { name: "keep-spire-nw", pos: { x: -19, y: -4.5, z: -42 }, scale: 0.78, heading: 0.85 },
    { name: "keep-spire-ne", pos: { x: 19, y: -4.5, z: -42 }, scale: 0.75, heading: -0.7 },
    { name: "keep-spire-w", pos: { x: -34, y: -5.5, z: -22 }, scale: 0.65, heading: 1.5 },
    { name: "keep-spire-e", pos: { x: 34, y: -5.5, z: -22 }, scale: 0.68, heading: -1.4 },
  ];
  for (const s of spires) {
    must(world.instantiate(spire, { name: s.name, position: s.pos, quaternion: og.transform.fromHeading(s.heading), scale: { x: s.scale, y: s.scale, z: s.scale } }));
  }

  // Dark chasm floor below the keep so nothing floats over lower sky fog.
  const chasmMat = must(og.render.standardMaterial(world, { color: { r: 0.055, g: 0.05, b: 0.055 }, roughness: 0.98 }));
  const chasm = must(world.spawn({ name: "chasm-bedrock", position: { x: 0, y: -10, z: -24 } }));
  must(world.insert(chasm, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 160, height: 1, depth: 160 })), material: chasmMat, castShadow: false, receiveShadow: false }));

  // Fiery amber hearth glow silhouetting the distant citadel and cool moonlight beyond the gate.
  const hearth = must(world.spawn({ name: "citadel-hearth-glow", position: { x: 0, y: 12, z: -46 } }));
  must(world.insert(hearth, og.PointLight, { color: { r: 1, g: 0.44, b: 0.14 }, intensity: 140, distance: 46, radius: 2.5, castShadow: false }));
  const moonFill = must(world.spawn({ name: "causeway-moon-fill", position: { x: 0, y: 5, z: -18 } }));
  must(world.insert(moonFill, og.PointLight, { color: { r: 0.45, g: 0.62, b: 0.95 }, intensity: 14, distance: 22, radius: 1.2, castShadow: false }));

  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.45, y: -0.6, z: 0.65 }) }));
  must(world.insert(sun, og.DirectionalLight, { color: { r: 0.95, g: 0.84, b: 0.72 }, intensity: 1.6, castShadow: true, shadowDistance: 65 }));
  const day = must(world.resource(og.DayNight));
  day.enabled = true;
  day.start = 17.6;
  day.speed = 0;
}
