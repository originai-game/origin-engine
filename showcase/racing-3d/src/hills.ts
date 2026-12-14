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
  must(world.instantiate(must(og.load.scene(world, "base/scatter/woods")), { name: "woods" }));
  must(world.resource(og.Wind)).speed = 4;
  // The surrounding range is scenery only.
  const range = must(og.terrain.load(world, "base/terrain/range"));
  must(world.insert(must(world.spawn({ name: "range" })), og.Terrain, { data: range.data }));
  must(world.instantiate(must(og.load.scene(world, "base/scatter/treeline")), { name: "treeline" }));
  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.45, y: -0.58, z: 0.68 }) }));
  must(world.insert(sun, og.DirectionalLight, { color: { r: 1.0, g: 0.93, b: 0.82 }, intensity: 2.6, castShadow: true }));
  must(world.resource(og.RenderSettings)).sky = true;
  Object.assign(must(world.resource(og.Clouds)), { enabled: true, lowCoverage: 0.36, lowDensity: 0.04, highCoverage: 0.25 });
}
