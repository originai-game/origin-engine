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

// The camera dives from where the whole valley stands under the sky to
// 4 m over the valley floor, so finer tiles stream in and fade over their
// parents as it comes down (the presentation checkpoint's terrain fade:
// packages/engine/tests/web/presentation-fork.ts).
function aim(world: World, camera: Camera, data: TerrainData, k: number) {
  camera.position = { x: 2962, y: groundAt(world, data, 2962, 64) + 4 + 90 * k * k, z: 64 + 200 * k * k };
  camera.quaternion = og.transform.lookAt(camera.position, { x: 2992, y: groundAt(world, data, 2992, -16) + 2, z: -16 });
}

// After the dive (the presentation check reads its first 110 ticks), the
// camera holds on the fall at (-17, -48) about the valley's centre from its
// pool, then on the scarp either side of it, for frame review.
const views = [
  { eye: { x: 2987, z: -72, up: 5 }, at: { x: 2983, y: 13, z: -49 } },
  { eye: { x: 3025, z: -80, up: 4 }, at: { x: 3025, y: 16, z: -50 } },
  // The short falls below it: 1.3 m at (-17, -61) and 0.5 m at (-13, -71).
  { eye: { x: 2990.5, z: -77, up: 1.8 }, at: { x: 2983.5, y: 6.5, z: -62 } },
  // The path's bridge over the stream at (-45, 3): from the bank beside
  // it, its parapets, copings and piers; then along its deck.
  { eye: { x: 2964, z: -14, up: 4 }, at: { x: 2955, y: 21, z: 3 } },
  { eye: { x: 2953, z: 1.5, up: 1.7 }, at: { x: 2964, y: 23.5, z: 9 } },
];

const fly = defineSystem("Fly", { reads: [og.Terrain], writes: [og.Camera] }, (_query, time, world) => {
  const terrain = must(world.get(world.find("terrain")!, og.Terrain));
  const camera = must(world.resource(og.Camera));
  const view = time.tick < 150
    ? undefined
    : views[time.tick < 330 ? 0 : time.tick < 510 ? 1 : time.tick < 630 ? 2 : time.tick < 690 ? 3 : 4];
  if (!view) return aim(world, camera, terrain.data, Math.max(0, 1 - time.tick / 120));
  camera.position = { x: view.eye.x, y: groundAt(world, terrain.data, view.eye.x, view.eye.z) + view.eye.up, z: view.eye.z };
  camera.quaternion = og.transform.lookAt(camera.position, view.at);
});

export default og.game({
  resources: [Sample],
  systems: [sample, fly],
  start(world) {
    const info = must(og.terrain.load(world, "base/terrain/valley"));
    const entity = must(world.spawn({ name: "terrain", position: { x: 3000, y: 0, z: 0 } }));
    world.insert(entity, og.Terrain, { data: info.data });
    // The terrain's stream and pools, from its water stage.
    const waters = must(world.spawn({ name: "water" }));
    world.insert(waters, og.Water, {});
    world.insert(waters, og.TerrainWater, { terrain: entity });
    // The path's bridges, laid by the terrain's roads stage.
    must(world.instantiate(must(og.load.scene(world, "base/scatter/path")), { position: { x: 3000, y: 0, z: 0 } }));
    // The sky by scattering: below the horizon, past the valley's edge, it
    // draws hazy green land through the air instead of a flat backdrop.
    const sky = must(world.resource(og.PhysicalSky));
    sky.enabled = true;
    sky.haze = 1;
    sky.groundAlbedo = { r: 0.12, g: 0.16, b: 0.08 };
    aim(world, must(world.resource(og.Camera)), info.data, 0);
  },
});
