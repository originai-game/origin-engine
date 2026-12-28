import { og } from "@origingame/engine";

// The game that draws the valley: its terrain, its river, its meadow and its
// woods.

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

export default og.game({
  start(world) {
    const info = must(og.terrain.load(world, "base/terrain/alpine-valley"));
    const position = { x: 0, y: 0, z: 0 };
    const terrain = must(world.spawn({ name: "terrain", position }));
    must(world.insert(terrain, og.Terrain, { data: info.data }));
    const water = must(world.spawn({ name: "water", position }));
    must(world.insert(water, og.Water, {}));
    must(world.insert(water, og.TerrainWater, { terrain }));
    const grass = must(world.spawn({ name: "grass", position }));
    must(world.insert(grass, og.GroundCover, { data: info.data, layers: 3, roadMin: 0.3, waterDepthMax: 0 }));
    const woods = must(og.load.scene(world, "base/scatter/valley-wood"));
    must(world.instantiate(woods, { name: "woods", position }));

    const camera = must(world.resource(og.Camera));
    camera.position = { x: -200, y: 120, z: 200 };
    camera.quaternion = og.transform.lookAt(camera.position, { x: 20, y: 30, z: -20 });
  },
});
