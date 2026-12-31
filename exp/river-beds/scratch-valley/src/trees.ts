import { og } from "@origingame/engine";
function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T { if (!r.ok) throw new Error(r.reason); return r.value; }
export default og.game({
  commands: {
    from: (world, a) => { const n = a.map(Number); const eye = { x: n[0]!, y: n[2]!, z: n[1]! }; const c = must(world.resource(og.Camera)); c.position = eye; c.quaternion = og.transform.lookAt(eye, { x: n[3]!, y: n[5]!, z: n[4]! }); c.fov = n[6] ?? 50; },
    hour: (world, [h, az]) => { const d = must(world.resource(og.DayNight)); d.start = Number(h); d.azimuth = Number(az ?? 0); },
  },
  start(world) {
    ["birch-a", "birch-b", "birch-c", "birch-d", "birch-e", "birch-f", "oak"].forEach((n, i) => {
      must(world.instantiate(must(og.load.gltf(world, `base/models/${n}`)), { name: n, position: { x: (i - 3) * 6.5, y: 0, z: 0 } }));
    });
    const day = must(world.resource(og.DayNight)); day.enabled = true; day.start = 10; day.speed = 0;
    must(world.resource(og.RenderSettings)).sky = true;
  },
});
