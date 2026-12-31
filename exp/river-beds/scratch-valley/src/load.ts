// Times a first start behind og.loading. LOAD=tavern|street|both.
import { defineSystem, og } from "@origingame/engine";
import type { World } from "@origingame/engine";
function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T { if (!r.ok) throw new Error(r.reason); return r.value; }
const ENV = (globalThis as { process?: { env: Record<string, string | undefined> } }).process?.env ?? {};
const LOAD = ENV.LOAD ?? "tavern";
const Ready = defineSystem("Ready", { reads: [] }, (_q, _t, world) => {
  if (!og.loading.status(world).done && og.loading.idle(world)) must(og.loading.done(world));
});
export default og.game({
  systems: [Ready],
  start(world: World) {
    must(og.loading.stage(world, { id: "load" }));
    if (LOAD !== "street") must(world.instantiate(must(og.load.scene(world, "base/places/tavern")), { name: "tavern", position: { x: 0, y: 0, z: 0 } }));
    if (LOAD !== "tavern") must(world.instantiate(must(og.load.scene(world, "base/districts/street")), { name: "street", position: { x: 500, y: 0, z: 0 } }));
    const day = must(world.resource(og.DayNight)); day.enabled = true; day.start = 15; day.speed = 0;
    must(world.resource(og.RenderSettings)).sky = true;
    if (ENV.QUALITY_GI === "off") must(world.resource(og.GlobalIllumination)).allowed = false;
    const c = must(world.resource(og.Camera));
    const eye = LOAD === "street" ? { x: 474, y: 1.7, z: -1 } : { x: 0.7, y: 1.8, z: 4.1 };
    c.position = eye; c.fov = 65;
    c.quaternion = og.transform.lookAt(eye, LOAD === "street" ? { x: 500, y: 4.2, z: 0.4 } : { x: -5, y: 1.1, z: -2.2 });
  },
});
