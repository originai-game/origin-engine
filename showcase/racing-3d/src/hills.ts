// The hills: the cooked terrain (og.terrain.load) as the heightfield every car
// drives on, the road flattened into it along the start, the sun and the sky.
import { og, type World } from "@origingame/engine";
import { must, named } from "./must.ts";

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
