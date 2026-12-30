import { og } from "@origingame/engine";
function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T { if (!r.ok) throw new Error(r.reason); return r.value; }
export default og.game({
  commands: {
    from: (world, a) => { const n = a.map(Number); const eye = { x: n[0]!, y: n[2]!, z: n[1]! }; const c = must(world.resource(og.Camera)); c.position = eye; c.quaternion = og.transform.lookAt(eye, { x: n[3]!, y: n[5]!, z: n[4]! }); c.fov = n[6] ?? 60; },
    ev: (world, [v]) => { const r = must(world.resource(og.RenderSettings)); r.autoExposure = false; r.exposure = Number(v); },
  },
  start(world) {
    const put = (n: string, x: number, y: number, z: number) => must(world.instantiate(must(og.load.gltf(world, `base/models/${n}`)), { name: n, position: { x, y, z } }));
    put("slab", 0, 0, -3.5); put("oak", 0, 0, 0); put("lantern", 0, 5, 7);
    const day = must(world.resource(og.DayNight)); day.enabled = true; day.start = 0; day.speed = 0;
    must(world.resource(og.RenderSettings)).sky = true;
  },
});
