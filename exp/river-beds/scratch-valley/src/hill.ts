import { og } from "@origingame/engine";
import type { World } from "@origingame/engine";
function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}
function ground(world: World, x: number, z: number): number {
  const t = must(world.get(world.find("terrain")!, og.Terrain));
  const at = must(og.terrain.sample(world, { data: t.data, origin: { x: 0, y: 0, z: 0 }, x, z }));
  return at.inside ? at.height : 0;
}
export default og.game({
  commands: {
    // x z h over the ground; tx tz and the height aimed at over the eye's ground.
    ev: (world, [v]) => { must(world.resource(og.RenderSettings)).exposure = Number(v); },
    from: (world, args) => {
      const [x, z, h, tx, tz, th] = args.map(Number) as [number, number, number, number, number, number];
      const g = ground(world, x, z);
      const eye = { x, y: g + h, z };
      const camera = must(world.resource(og.Camera));
      camera.position = eye;
      camera.quaternion = og.transform.lookAt(eye, { x: tx, y: eye.y + th, z: tz });
      camera.fov = 50;
    },
    wind: (world, [s]) => { must(world.resource(og.Wind)).speed = Number(s); },
    sun: (world, [h, azimuth]) => { const d = must(world.resource(og.DayNight)); d.start = Number(h); d.azimuth = Number(azimuth); },
    tree: (world, [name, x, z, turn, scale]) => {
      const m = must(og.load.gltf(world, `base/models/${name}`));
      const s = Number(scale ?? 1);
      must(world.instantiate(m, { name: `lone/${x}/${z}`, position: { x: Number(x), y: ground(world, Number(x), Number(z)) - 0.1, z: Number(z) }, quaternion: og.transform.fromHeading(Number(turn ?? 0)), scale: { x: s, y: s, z: s } }));
    },
  },
  start(world) {
    const info = must(og.terrain.load(world, "base/terrain/hillside"));
    must(world.insert(must(world.spawn({ name: "terrain", position: { x: 0, y: 0, z: 0 } })), og.Terrain, { data: info.data }));
    const far = must(og.terrain.load(world, "base/terrain/ranges"));
    const mid = must(og.terrain.sample(world, { data: far.data, origin: { x: 0, y: 0, z: 0 }, x: 0, z: 0 }));
    must(world.insert(must(world.spawn({ name: "ranges", position: { x: 0, y: -mid.height - 120, z: 0 } })), og.Terrain, { data: far.data }));
    must(world.instantiate(must(og.load.scene(world, "base/scatter/hillwood")), { name: "wood", position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(must(world.spawn({ name: "meadow", position: { x: 0, y: 0, z: 0 } })), og.GroundCover, { data: info.data }));
    const day = must(world.resource(og.DayNight));
    day.enabled = true;
    day.start = 9.5;
    day.speed = 0;
    must(world.resource(og.RenderSettings)).sky = true;
    must(world.resource(og.Camera)).far = 20000;
  },
});
