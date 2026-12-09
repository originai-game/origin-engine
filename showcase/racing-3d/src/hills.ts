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
  // A flattened track in the terrain itself: its heightfield carries the
  // car and its surface receives the skid decals, with no covering mesh.
  for (let z = ROAD.z0; z <= ROAD.z1; z += 5) {
    must(og.terrain.edit(world, info.data, { mode: "flatten", center: { x: START.x, y: ground + 0.1, z }, radius: ROAD.w, strength: 1, falloff: 0.4 }));
  }
  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.3, y: -0.8, z: 0.4 }) }));
  must(world.insert(sun, og.DirectionalLight, { intensity: 0.87, castShadow: true }));
  must(world.resource(og.RenderSettings)).sky = true;
}
