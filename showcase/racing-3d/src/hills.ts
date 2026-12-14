// The hills: the cooked terrain (og.terrain.load) as the heightfield every car
// drives on, the road flattened into it along the start, the sun and the sky.
import { defineResource, f32, og, type World } from "@origingame/engine";
import { must, named } from "./must.ts";

/** Where the car starts, on the hills' middle. */
export const START = { x: 0, z: -40 };
/** The road: its width and where it runs along z, from behind the start. */
export const ROAD = { w: 14, z0: -46, z1: -6 };

/** The hills as the rest of the game stands on them: the ground's height at START before the road was flattened into it. */
export const Hills = defineResource("Hills", { startGround: f32() });

/** The hills' height at a point (og.terrain.sample of the loaded heightfield). */
export function groundAt(world: World, x: number, z: number): number {
  const data = must(world.get(named(world, "hills"), og.Terrain)).data;
  return must(og.terrain.sample(world, { data, origin: { x: 0, y: 0, z: 0 }, x, z })).height;
}

export function startHills(world: World): void {
  const info = must(og.terrain.load(world, "base/terrain/hills"));
  const hills = must(world.spawn({ name: "hills" }));
  must(world.insert(hills, og.Terrain, { data: info.data }));
  must(world.insert(hills, og.Collider, { shape: "heightfield", mesh: info.geometry, friction: 1 }));
  const ground = groundAt(world, START.x, START.z);
  must(world.resource(Hills)).startGround = ground;
  // A flattened paved track in the terrain itself: its heightfield carries the
  // car and its asphalt surface receives the skid decals, with no covering mesh.
  for (let z = ROAD.z0; z <= ROAD.z1; z += 5) {
    must(og.terrain.edit(world, info.data, { mode: "flatten", center: { x: START.x, y: ground + 0.1, z }, radius: ROAD.w, strength: 1, falloff: 0.4 }));
  }
  for (let z = ROAD.z0; z <= ROAD.z1; z += 2) {
    must(og.terrain.edit(world, info.data, { mode: "paint", layer: 2, center: { x: START.x, y: ground + 0.1, z }, radius: 5.5, strength: 1, falloff: 0.25 }));
  }
  // Level the garage showroom pad so the turntable sits flush beneath the tyres.
  const padY = groundAt(world, 50, 52);
  must(og.terrain.edit(world, info.data, { mode: "flatten", center: { x: 50, y: padY, z: 52 }, radius: 10, strength: 1, falloff: 0.35 }));
  must(og.terrain.edit(world, info.data, { mode: "paint", layer: 2, center: { x: 50, y: padY, z: 52 }, radius: 8, strength: 1, falloff: 0.3 }));
  // Alpine conifers framing the hills around the track, kept clear of the
  // starting corridor, the circuit loop, and the garage showroom corner.
  const pine = must(og.load.gltf(world, "base/models/alpine-pine"));
  const wood = must(og.load.gltfInfo(world, pine)).parts[0]!.geometry;
  const grove: ReadonlyArray<readonly [number, number, number]> = [
    [-16, -42, 1.15], [-22, -26, 0.95], [-19, -8, 1.25], [16, -46, 1.1],
    [22, -30, 1.3], [19, -14, 0.9], [28, -4, 1.2], [14, 10, 1.15],
    [26, 20, 1.0], [10, 32, 1.25], [-14, 36, 1.1], [-36, 42, 1.3],
    [-64, 24, 1.15], [-70, -14, 1.2], [-44, -40, 1.05], [-26, -34, 1.15],
    [-20, -20, 0.9], [-36, -12, 1.25], [-40, 4, 1.1], [34, -44, 1.2],
    [42, -22, 1.35], [38, 6, 1.1], [24, 44, 1.05], [-52, 34, 1.2],
    [8, -62, 1.15], [-18, -70, 1.25], [-52, -62, 1.1], [32, -60, 1.0],
    [64, 54, 1.3], [58, 66, 1.05], [40, 64, 1.2],
    [17, -52, 0.8], [12, -56, 1.25], [28, -57, 1.4], [42, -62, 1.1],
    [-12, -22, 0.85], [-16, -17, 1.3], [14, -19, 1.35], [12, -14, 0.7],
    [8, 9, 1.5], [4, 25, 1.2], [-4, 27, 1.45], [-8, 31, 0.95],
    [-48, 38, 0.9], [-56, 36, 1.5], [-69, 28, 1.2], [-72, 6, 1.35],
    [-74, -23, 1.5], [-66, -42, 1.2], [-43, -60, 0.9], [-28, -74, 1.5],
  ];
  for (let i = 0; i < grove.length; i++) {
    const [x, z, s] = grove[i]!;
    const y = groundAt(world, x, z) - 0.15;
    const tree = must(world.instantiate(pine, {
      name: `pine-${i}`,
      position: { x, y, z },
      quaternion: og.transform.fromHeading(i * 1.17),
      scale: { x: s, y: s, z: s },
    }));
    must(world.set(tree, og.Model, { sway: 1 }));
    must(world.insert(tree, og.Collider, { shape: "capsules", mesh: wood }));
  }
  must(world.resource(og.Wind)).speed = 4;
  // The surrounding range is scenery only.
  const range = must(og.terrain.load(world, "base/terrain/range"));
  must(world.insert(must(world.spawn({ name: "range" })), og.Terrain, { data: range.data }));
  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.45, y: -0.58, z: 0.68 }) }));
  must(world.insert(sun, og.DirectionalLight, { color: { r: 1.0, g: 0.93, b: 0.82 }, intensity: 2.6, castShadow: true }));
  must(world.resource(og.RenderSettings)).sky = true;
  Object.assign(must(world.resource(og.Clouds)), { enabled: true, lowCoverage: 0.36, lowDensity: 0.04, highCoverage: 0.25 });
}
