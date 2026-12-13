// The keep's courtyard: flagstones inside four walls, a column and a brazier
// at each corner, the Ash Gate on the north wall, banners, low fog and the
// evening sun. Its stone and wood each answer a blade in their own way.
// content/nav/courtyard.ts bakes the same solids into the revenant's navmesh.
import { og, type Vector3, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** Collision layers. */
export const LAYER_WORLD = 1;
export const LAYER_BODIES = 2;
export const LAYER_RAGDOLLS = 4;
export const LAYER_PROPS = 8;

/** Surface tags (og.Collider.surfaceTag) og.play.surfaceResolve answers for. */
export const SURFACE_STONE = 1;
export const SURFACE_WOOD = 2;
/** The surface event kind of a blade striking the courtyard (og.play.surfaceDefine). */
export const STRIKE = 1;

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
  must(og.play.surfaceDefine(world, SURFACE_STONE, STRIKE, { vfx: "base/vfx/cinematic-realism/impact", sound: "base/sounds/hit-armor", loudness: 1.2 }));
  must(og.play.surfaceDefine(world, SURFACE_WOOD, STRIKE, { vfx: "base/vfx/cinematic-realism/impact-wood", sound: "base/sounds/hit-heavy", loudness: 0.8 }));
  const floorMat = must(og.render.standardMaterial(world, { ...stoneMaps(world, "flagstone", { x: 9, y: 9 }), color: { r: 0.66, g: 0.62, b: 0.58 }, normalScale: { x: 1.4, y: 1.4 }, stochastic: 1 }));
  const floor = must(world.spawn({ name: "courtyard-floor", position: { x: 0, y: -0.25, z: 0 } }));
  must(world.insert(floor, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 26, height: 0.5, depth: 26 })), material: floorMat, receiveShadow: true, castShadow: false }));
  must(world.insert(floor, og.Collider, { shape: "box", size: { x: 26, y: 0.5, z: 26 }, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));

  const wallMat = must(og.render.standardMaterial(world, {
    map: must(og.load.texture(world, "base/textures/castle-stone-diff")),
    normalMap: must(og.load.texture(world, "base/textures/castle-stone-nor")),
    normalScale: { x: 1.35, y: 1.35 },
    mapRepeat: { x: 8, y: 2 },
    normalMapRepeat: { x: 8, y: 2 },
    roughness: 0.9,
    color: { r: 0.72, g: 0.68, b: 0.64 },
    grime: 1,
    grimeColor: { r: 0.05, g: 0.045, b: 0.04 },
    grimeHeight: 1.2,
    stains: 0.6,
  }));
  const walls: readonly { name: string; pos: Vector3; size: Vector3 }[] = [
    { name: "wall-north", pos: { x: 0, y: 2.25, z: -12.6 }, size: { x: 26, y: 4.5, z: 1.2 } },
    { name: "wall-south", pos: { x: 0, y: 2.25, z: 12.6 }, size: { x: 26, y: 4.5, z: 1.2 } },
    { name: "wall-west", pos: { x: -12.6, y: 2.25, z: 0 }, size: { x: 1.2, y: 4.5, z: 26 } },
    { name: "wall-east", pos: { x: 12.6, y: 2.25, z: 0 }, size: { x: 1.2, y: 4.5, z: 26 } },
  ];
  for (const w of walls) {
    const e = must(world.spawn({ name: w.name, position: w.pos }));
    must(world.insert(e, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: w.size.x, height: w.size.y, depth: w.size.z })), material: wallMat, castShadow: true, receiveShadow: true }));
    must(world.insert(e, og.Collider, { shape: "box", size: w.size, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));
  }
  // Fortress battlements crowning the four keep walls.
  const merlonGeo = must(og.render.boxGeometry(world, { width: 1.2, height: 0.85, depth: 1.2 }));
  let merlonIdx = 0;
  for (let d = -10.5; d <= 10.5; d += 3.0) {
    for (const [x, z] of [[d, -12.6], [d, 12.6], [-12.6, d], [12.6, d]] as const) {
      if (z < -12 && Math.abs(x) < 3.2) continue;
      const m = must(world.spawn({ name: `merlon-${merlonIdx++}`, position: { x, y: 4.9, z } }));
      must(world.insert(m, og.Mesh, { geometry: merlonGeo, material: wallMat, castShadow: true, receiveShadow: true }));
    }
  }

  const column = must(og.load.gltf(world, "base/models/column"));
  for (const [i, [x, z]] of COLUMNS.entries()) {
    const col = must(world.instantiate(column, { name: `column-${i}`, position: { x, y: 0, z } }));
    must(world.insert(col, og.Collider, { shape: "cylinder", radius: 0.65, height: 4.5, offset: { x: 0, y: 2.25, z: 0 }, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));
  }
  const brazier = must(og.load.gltf(world, "base/models/brazier"));
  const fire = must(og.load.vfx(world, "base/vfx/cinematic-realism/campfire"));
  for (const [i, [x, z]] of BRAZIERS.entries()) {
    must(world.instantiate(brazier, { name: `brazier-${i}`, position: { x, y: 0, z } }));
    const flame = must(world.spawn({ name: `brazier-light-${i}`, position: { x, y: 1.45, z } }));
    must(world.insert(flame, og.PointLight, { color: { r: 1, g: 0.56, b: 0.24 }, intensity: 16, distance: 14, radius: 0.25, castShadow: i < 2 }));
    must(world.insert(flame, og.Vfx, { asset: fire, scale: 0.55, seed: i + 1, startTick: world.tick, despawn: false }));
  }

  // Low fog over the flagstones.
  const fog = must(world.spawn({ name: "ground-fog", position: { x: 0, y: 0.05, z: 0 } }));
  must(world.insert(fog, og.Vfx, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/ground-fog")), scale: 2.2, seed: 7, startTick: world.tick, despawn: false }));

  // The Ash Gate on the north wall (pivot at its foot, 5.2 m high) and its glow.
  must(world.instantiate(must(og.load.gltf(world, "base/models/gothic-arch")), { name: "ash-gate-arch", position: { x: 0, y: 0, z: -11.35 }, scale: { x: 1.15, y: 1, z: 1 } }));
  const glow = must(world.spawn({ name: "ash-gate-glow", position: { x: 0, y: 3.1, z: -10.5 } }));
  must(world.insert(glow, og.PointLight, { color: { r: 1, g: 0.48, b: 0.2 }, intensity: 18, distance: 14, radius: 0.4, castShadow: false }));

  // War banners flanking the gate and on the side walls (pivot at the foot, 4.1 m high).
  const banner = must(og.load.gltf(world, "base/models/war-banner"));
  const banners = [[-5.2, -11.45, 0], [5.2, -11.45, 0], [-11.45, -3.4, 0.5], [11.45, -3.4, -0.5]] as const;
  for (const [i, [x, z, turns]] of banners.entries()) {
    must(world.instantiate(banner, { name: `war-banner-${i}`, position: { x, y: 0, z }, quaternion: og.transform.fromHeading(turns * Math.PI) }));
  }

  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.45, y: -0.6, z: 0.65 }) }));
  must(world.insert(sun, og.DirectionalLight, { color: { r: 0.95, g: 0.84, b: 0.72 }, intensity: 1.6, castShadow: true, shadowDistance: 36 }));
  const day = must(world.resource(og.DayNight));
  day.enabled = true;
  day.start = 17.6;
  day.speed = 0;
}
