import { og, defineResource, defineSystem, f32 } from "@origingame/engine";
import type { Camera, TerrainData, World } from "@origingame/engine";

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

const Sample = defineResource("Sample", { height: f32() });
const sample = defineSystem("SampleTerrain", { reads: [og.Terrain], writes: [Sample] }, (_query, time, world) => {
  // The terrain's data from its entity, not a module variable: a restore brings it back.
  const terrain = must(world.get(world.find("terrain")!, og.Terrain));
  const ground = must(og.terrain.sample(world, {
    data: terrain.data, origin: { x: 3000, y: 0, z: 0 }, x: 2960 + time.tick / 60, z: 36,
  }));
  must(world.resource(Sample)).height = ground.height;
});

// The ground's height under world x, z (the valley stands at x = 3000).
function groundAt(world: World, data: TerrainData, x: number, z: number): number {
  return must(og.terrain.sample(world, { data, origin: { x: 3000, y: 0, z: 0 }, x, z })).height;
}

// The camera dives from above the whole valley to 4 m over the valley floor, so finer
// tiles stream in and fade over their parents as it comes down (the
// presentation checkpoint's terrain fade:
// packages/engine/tests/web/presentation-fork.ts).
function aim(world: World, camera: Camera, data: TerrainData, k: number) {
  camera.position = { x: 2962, y: groundAt(world, data, 2962, 64) + 4 + 480 * k * k, z: 64 + 360 * k * k };
  camera.quaternion = og.transform.lookAt(camera.position, { x: 2992, y: groundAt(world, data, 2992, -16) + 2, z: -16 });
}

const fly = defineSystem("Fly", { reads: [og.Terrain], writes: [og.Camera] }, (_query, time, world) => {
  const terrain = must(world.get(world.find("terrain")!, og.Terrain));
  aim(world, must(world.resource(og.Camera)), terrain.data, Math.max(0, 1 - time.tick / 120));
});

export default og.game({
  resources: [Sample],
  systems: [sample, fly],
  start(world) {
    const info = must(og.terrain.load(world, "base/terrain/valley"));
    const entity = must(world.spawn({ name: "terrain", position: { x: 3000, y: 0, z: 0 } }));
    world.insert(entity, og.Terrain, { data: info.data });
    // The terrain's stream and pools, from its water stage.
    world.insert(must(world.spawn({ name: "water" })), og.Water, { terrain: entity });
    aim(world, must(world.resource(og.Camera)), info.data, 0);
  },
});
