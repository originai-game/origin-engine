import { og } from "@origingame/engine";
function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T { if (!r.ok) throw new Error(r.reason); return r.value; }
export default og.game({
  systems: [],
  start(world) {
    const info = must(og.terrain.load(world, "base/terrain/world"));
    const entity = must(world.spawn({ name: "terrain", position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(entity, og.Terrain, { data: info.data }));
    const water = must(world.spawn({ name: "water" }));
    must(world.insert(water, og.Water, {})); must(world.insert(water, og.TerrainWater, { terrain: entity }));
    const camera = must(world.resource(og.Camera));
    camera.position = { x: 480, y: 160, z: -90 }; camera.quaternion = og.transform.lookAt(camera.position, { x: 612, y: 60, z: -200 });
    const s = must(world.resource(og.RenderSettings)); s.sky = true; s.autoExposure = false;
  },
});
