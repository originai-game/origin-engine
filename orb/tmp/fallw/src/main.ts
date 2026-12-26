import { defineSystem, og, type TerrainData, type World } from "@origingame/engine";
function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T { if (!r.ok) throw new Error(r.reason); return r.value; }
let data: TerrainData;
// In the canyon, under one fall, then down past the next two.
const stops = [
  { from: 0, x: 622, y: 90.5, z: -187, tx: 599, ty: 94, tz: -199 },
  { from: 6, x: 659, y: 54.5, z: -184, tx: 646, ty: 58, tz: -184 },
  { from: 9.5, x: 700, y: 39, z: -184, tx: 686, ty: 38, tz: -184 },
];
// Over two rivers' meeting, where pools lie beside lower ground: heights from the ground there.
const banks = [
  { from: 13, x: -425, z: 300, up: 55, tx: -475, tz: 236, tup: 0 },
  { from: 14, x: -440, z: 225, up: 14, tx: -475, tz: 240, tup: 0 },
  { from: 15, x: -505, z: 225, up: 14, tx: -478, tz: 243, tup: 0 },
];
const Walk = defineSystem("Walk", { access: { resources: [og.Time], resourcesWrite: [og.Camera] }, reads: [og.Terrain, og.Transform] }, (_q, _t, world: World) => {
  const t = must(world.resource(og.Time)).elapsed;
  let k = 0; while (k + 1 < stops.length && t >= stops[k + 1]!.from - 1.5) k++;
  const view = banks.findLast(v => t >= v.from);
  if (view) {
    const y = (x: number, z: number) => { return must(og.terrain.sample(world, { data, x, z })).height; };
    const camera = must(world.resource(og.Camera));
    camera.position = { x: view.x, y: y(view.x, view.z) + view.up, z: view.z };
    camera.quaternion = og.transform.lookAt(camera.position, { x: view.tx, y: y(view.tx, view.tz) + view.tup, z: view.tz });
    return;
  }
  const b = stops[k]!, a = stops[Math.max(k - 1, 0)]!;
  const s = k === 0 ? 1 : Math.min((t - (b.from - 1.5)) / 1.5, 1);
  const mix = (p: number, q: number) => p + (q - p) * s;
  const camera = must(world.resource(og.Camera));
  camera.position = { x: mix(a.x, b.x), y: mix(a.y, b.y), z: mix(a.z, b.z) };
  camera.quaternion = og.transform.lookAt(camera.position, { x: mix(a.tx, b.tx), y: mix(a.ty, b.ty), z: mix(a.tz, b.tz) });
});
export default og.game({
  systems: [Walk],
  start(world) {
    const info = must(og.terrain.load(world, "base/terrain/world"));
    data = info.data;
    const entity = must(world.spawn({ name: "terrain", position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(entity, og.Terrain, { data: info.data }));
    must(world.insert(entity, og.Collider, { shape: "heightfield", mesh: info.geometry, layers: 1 }));
    const water = must(world.spawn({ name: "water" }));
    must(world.insert(water, og.Water, {})); must(world.insert(water, og.TerrainWater, { terrain: entity }));
    const s = must(world.resource(og.RenderSettings)); s.sky = true; s.autoExposure = false;
    const sun = world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.3, y: -0.8, z: -0.5 }) });
    if (sun.ok) world.insert(sun.value, og.DirectionalLight, { intensity: 1.1, castShadow: true, shadowDistance: 120 });
  },
});
