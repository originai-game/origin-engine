// The street and the tavern of `og api`, by day, by night and by candlelight.
// from:x:z:h:tx:tz:th looks from x z, h over the ground's 0, at tx tz th. hour:h:azimuth. The street stands at x 500.
import { defineResource, defineSystem, f32, og, Vector3 as Vec } from "@origingame/engine";
import type { World } from "@origingame/engine";
function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T { if (!r.ok) throw new Error(r.reason); return r.value; }
function view(world: World, n: readonly number[]): void {
  const eye = { x: n[0]!, y: n[2]!, z: n[1]! };
  const c = must(world.resource(og.Camera));
  c.position = eye; c.quaternion = og.transform.lookAt(eye, { x: n[3]!, y: n[5]!, z: n[4]! }); c.fov = n[6] ?? 55;
}
const Way = defineResource("Way", { from: Vec(), to: Vec(), at: Vec(), seconds: f32(0), since: f32(0) });
const Ride = defineSystem("Ride", { reads: [], writes: [og.Camera, Way] }, (_q, time, world) => {
  const ride = must(world.resource(Way));
  if (ride.seconds <= 0) return;
  ride.since += time.dt;
  const t = Math.min(ride.since / ride.seconds, 1), mix = (a: number, b: number) => a + (b - a) * t;
  const eye = { x: mix(ride.from.x, ride.to.x), y: mix(ride.from.y, ride.to.y), z: mix(ride.from.z, ride.to.z) };
  const c = must(world.resource(og.Camera));
  c.position = eye; c.quaternion = og.transform.lookAt(eye, ride.at); c.fov = 65;
});
export default og.game({
  resources: [Way],
  systems: [Ride, ...og.systems.interact],
  commands: {
    ride: (world, a) => { const n = a.map(Number), p = (i: number) => ({ x: n[i]!, y: n[i + 2]!, z: n[i + 1]! }); const w = must(world.resource(Way)); w.from = p(0); w.to = p(3); w.at = p(6); w.seconds = n[9]!; w.since = 0; },
    from: (world, a) => view(world, a.map(Number)),
    hour: (world, [h, az]) => { const d = must(world.resource(og.DayNight)); d.start = Number(h); d.azimuth = Number(az ?? 0); },
    ev: (world, [v]) => { must(world.resource(og.RenderSettings)).exposure = Number(v); },
    lamp: (world, [x, y, z]) => {
      const e = must(world.spawn({ name: `lamp-${x}-${z}`, position: { x: Number(x), y: Number(y), z: Number(z) } }));
      must(world.insert(e, og.PointLight, { color: { r: 1, g: 0.62, b: 0.3 }, intensity: 0.004, distance: 14, radius: 0.08, castShadow: true }));
    },
    // dense:x:y:z:sx:sy:sz:spacing: live probes that close in a box of that size about that point. gi:spacing: the cascades' own.
    dense: (world, a) => {
      const n = a.map(Number);
      const e = must(world.spawn({ name: "dense", position: { x: n[0]!, y: n[1]!, z: n[2]! } }));
      must(world.insert(e, og.Volume, { size: { x: n[3]!, y: n[4]!, z: n[5]! } }));
      must(world.insert(e, og.IrradianceRegion, { spacing: n[6]!, update: "live" }));
    },
    rays: (world, [v]) => { must(world.resource(og.RenderSettings)).giRays = Number(v); },
    compile: (world) => { og.render.compile(world); },
    gi: (world, [v]) => { must(world.resource(og.GlobalIllumination)).spacing = Number(v); },
    doors: (world, [x, z]) => {
      const out: string[] = []; let best = Infinity, near: any = 0;
      for (const e of must(og.play.entitiesWith(world, "og.Door"))) {
        const p = must(og.transform.localToWorld(world, e, { x: 0, y: 0, z: 0 }));
        if (Math.abs(p.x) > 30) continue;
        out.push(`DOOR ${p.x.toFixed(2)} ${p.y.toFixed(2)} ${p.z.toFixed(2)} swing ${must(world.get(e, og.Door)).swing.toFixed(2)}`);
        const d = Math.hypot(p.x - Number(x), p.z - Number(z)) + (Math.abs(p.y) > 1 ? 99 : 0) + (Math.abs(must(world.get(e, og.Door)).swing) < 1 ? 99 : 0); if (d < best) { best = d; near = e; }
      }
      if (x === undefined) throw new Error(out.join("\n"));
      must(world.set(near, og.Door, { open: true }));
    },
    spots: (world) => {
      const t = "base/places/tavern#spots"; const out: string[] = [];
      for (const row of must(og.table.rows(world, t))) { const s = must(og.table.get(world, row, og.Spot)) as any; out.push(["SPOT", s.kind, s.role, s.position.x.toFixed(2), s.position.y.toFixed(2), s.position.z.toFixed(2), "yaw", s.yaw.toFixed(2), "size", s.size?.x?.toFixed(1), s.size?.z?.toFixed(1)].join(" ")); }
      throw new Error(out.join("\n"));
    },
  },
  start(world) {
    must(world.instantiate(must(og.load.scene(world, "base/places/tavern")), { name: "tavern", position: { x: 0, y: 0, z: 0 } }));
    must(world.instantiate(must(og.load.scene(world, "base/districts/street")), { name: "street", position: { x: 500, y: 0, z: 0 } }));
    must(og.table.load(world, "base/places/tavern#spots", og.Spot));
    const day = must(world.resource(og.DayNight)); day.enabled = true; day.start = 10; day.speed = 0;
    must(world.resource(og.RenderSettings)).sky = true;
    view(world, [470, -6, 1.7, 500, -1, 4]);
  },
});
