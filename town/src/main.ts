import { defineSystem, og, type Entity, type World } from "@origingame/engine";
function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T { if (!r.ok) throw new Error(r.reason); return r.value; }
const LIB = "base/anim/quaternius-ual/ual1-in-place", PAINT = ["red", "blue", "white", "green", "silver"], BODY_Y = -0.414;
const NAMES = ["fl", "fr", "rl", "rr"];
let roads: never;
const wheels: Entity[][] = [], cars: Entity[] = [], walkers: { e: Entity; a: number[]; b: number[] }[] = [];

/** Each wheel where its car has it. */
const WheelPoses = defineSystem("WheelPoses", { reads: [og.Vehicle], writes: [og.Transform], phase: "late" }, (_q, _t, world) => {
  cars.forEach((car, i) => { const w = og.physics.vehicleWheels(world, car); if (w.ok) w.value.forEach((p, k) => must(world.set(wheels[i]![k]!, og.Transform, { position: p.position, quaternion: p.quaternion }))); });
});
/** To and fro across the street. */
const Walk = defineSystem("Walk", { reads: [og.Transform], writes: [og.NavAgent] }, (_q, time, world) => {
  for (const [i, w] of walkers.entries()) {
    const n = must(world.get(w.e, og.NavAgent)); if (n.status !== 2 && time.tick % 600 !== i * 97) continue;
    const over = Math.floor((time.tick + i * 200) / 900) % 2 === 1, to = over ? w.b : w.a;
    must(world.set(w.e, og.NavAgent, { target: { x: to[0]!, y: 0.14, z: to[1]! }, seeking: true }));
  }
});
/** How they stand and talk, feet under the hips. */
const STAND = "base/anim/tripo/standing-relax#standing_relax", TALK = "Idle_Talking_Loop", AGREE = "base/anim/tripo/agree#agree";
const clip = (world: World, target: never, pose: string) => must(og.anim.libraryClip(world, { id: (pose.includes("#") ? pose : `${LIB}#${pose}`) as never, target })).clip;
/** A walker is drawn standing while it stands. */
const Gait = defineSystem("Gait", { reads: [og.NavAgent, og.Skeleton], writes: [og.AnimationPlayer], phase: "late" }, (_q, _t, world) => {
  for (const w of walkers) { const v = must(world.get(w.e, og.NavAgent)).velocity, go = Math.hypot(v.x, v.z) > 0.2, asset = must(world.get(w.e, og.Skeleton)).asset as never; const want = clip(world, asset, go ? "Walk_Loop" : STAND); if (must(world.get(w.e, og.AnimationPlayer)).clip !== want) must(world.set(w.e, og.AnimationPlayer, { clip: want })); }
});
const folk: Entity[] = [];
/** Says which doors move, in the house with rooms. */
const Doors = defineSystem("Doors", { reads: [og.Door], writes: [] }, (_q, time, world) => {
  if (!world.find("house")) return;
  for (const e of must(og.play.entitiesWith(world, "og.Door"))) { const d = must(world.get(e, og.Door)); if (d.ajar === 0 && d.open) console.log(`OPENS ${time.tick} ${world.nameOf(e)}`); if (d.ajar === 1 && !d.open) console.log(`SHUTS ${time.tick} ${world.nameOf(e)}`); }
});
let trail: { of: Entity; far: number; high: number; side: number; clear: number; yaw: number | null; reach: number } | null = null;
/** The camera behind someone as they go about, moved round them to where no wall is between. */
const Trail = defineSystem("Trail", { reads: [og.Transform], writes: [og.Camera], phase: "late" }, (_q, _t, world) => {
  if (!trail) return;
  const t = trail, { position: p, quaternion: q } = must(world.get(t.of, og.Transform)), camera = must(world.resource(og.Camera));
  const own = Math.atan2(2 * (q.x * q.z + q.w * q.y), 1 - 2 * (q.x * q.x + q.y * q.y)), head = { x: p.x, y: p.y + 1.6, z: p.z }, long = Math.hypot(t.far, t.high - 1.6);
  const open = (yaw: number) => {
    const hit = must(og.physics.castRay(world, { origin: head, direction: { x: -Math.sin(yaw) * t.far / long, y: (t.high - 1.6) / long, z: -Math.cos(yaw) * t.far / long }, maxDistance: long + 0.5, filter: { exclude: t.of } } as never)) as { distance: number } | null;
    return Math.min(long, hit ? hit.distance - 0.5 : long);
  };
  const best = [0.35, -0.35, 0.8, -0.8, 1.3, -1.3, 1.9, -1.9, 2.5, -2.5, Math.PI].find((s) => open(own + s) >= long) ?? t.side;
  // Back behind them once that has been open for a second.
  t.clear = best === t.side ? 0 : t.clear + 1;
  if (open(own + t.side) < long || t.clear > 60) { t.side = best; t.clear = 0; }
  const goal = own + t.side; t.yaw ??= goal;
  t.yaw += Math.atan2(Math.sin(goal - t.yaw), Math.cos(goal - t.yaw)) * 0.03;
  const room = Math.max(0.8, open(t.yaw)); t.reach = room < t.reach ? room : t.reach + (room - t.reach) * 0.04;
  const k = t.reach / long;
  camera.position = { x: p.x - Math.sin(t.yaw) * t.far * k, y: head.y + (t.high - 1.6) * k, z: p.z - Math.cos(t.yaw) * t.far * k };
  camera.fov = 48; camera.quaternion = og.transform.lookAt(camera.position, { x: p.x, y: p.y + 1.15, z: p.z });
});
let every = 0;
/** One number of all the people and doors, every so many ticks: two builds that print the same lines simulate the same town. */
const Digest = defineSystem("Digest", { reads: [og.Resident, og.ResidentLook, og.NavAgent, og.Transform, og.Model, og.CrowdAnimation, og.Door], writes: [], phase: "late" }, (_q, time, world) => {
  if (!every || time.tick % every) return;
  let h = 0x811c9dc5; const add = (v: unknown) => { const t = JSON.stringify(v); for (let i = 0; i < t.length; i++) h = Math.imul(h ^ t.charCodeAt(i), 0x01000193); };
  for (const e of folk) for (const c of [og.Resident, og.ResidentLook, og.NavAgent, og.Transform, og.Model, og.CrowdAnimation]) add(must(world.get(e, c as never)));
  for (const e of must(og.play.entitiesWith(world, "og.Door"))) { add(must(world.get(e, og.Door))); add(must(world.get(e, og.Transform))); }
  console.log(`DIGEST ${time.tick} ${(h >>> 0).toString(16)}`);
});
/** What goes on at the kerbs, sampled ten times a second: who stands still and why, who is in the roadway, and which cars drive through someone. */
const kerbs = { on: false, from: 0, stood: new Map<number, { t: number; x: number; z: number; road: boolean; corner: boolean; state: string }>(), stands: [] as { s: number; x: number; z: number; road: boolean; corner: boolean; state: string }[], road: new Map<number, number>(), crossings: [] as number[], hits: new Set<string>(), hit: [] as string[], held: new Map<number, number>(), holds: [] as number[], waiting: new Map<number, { t: number; at: string }>(), waits: [] as { s: number; at: string }[], most: {} as Record<string, number>, crowds: {} as Record<string, number> };
const XS = [-100, -35, 35, 100], ZS = [-62, 0, 62], off = (v: number, of: number[]) => Math.min(...of.map((o) => Math.abs(v - o)));
const Kerbs = defineSystem("Kerbs", { reads: [og.Resident, og.ResidentLook, og.NavAgent, og.Transform, og.Model, og.Driver], writes: [], phase: "late" }, (_q, time, world) => {
  if (!kerbs.on || time.tick % 6) return;
  const k = kerbs, t = time.tick / 60; k.from ||= t;
  const at = cars.map((c) => { const d = must(world.get(c, og.Driver)), { position: p, quaternion: q } = must(world.get(c, og.Transform)), x = 2 * (q.x * q.z + q.w * q.y), z = 1 - 2 * (q.x * q.x + q.y * q.y), n = Math.hypot(x, z) || 1; return { p, x: x / n, z: z / n, v: d.speed, blocked: d.state === "blocked" }; });
  at.forEach((c, i) => { if (c.blocked && c.v < 0.3) { if (!k.held.has(i)) k.held.set(i, t); } else if (k.held.has(i)) { k.holds.push(t - k.held.get(i)!); k.held.delete(i); } });
  const groups: Record<string, string[]> = {}, inside = new Set<string>();
  folk.forEach((e, i) => {
    const p = must(world.get(e, og.Transform)).position, r = must(world.get(e, og.Resident)), v = must(world.get(e, og.NavAgent)).velocity, out = must(world.get(e, og.Model)).visible || must(world.get(e, og.ResidentLook)).whole;
    const dx = off(p.x, XS), dz = off(p.z, ZS), road = out && (dx < 3.5 || dz < 3.5), corner = dx < 9 && dz < 9, still = out && Math.hypot(v.x, v.z) < 0.15;
    if (road) { if (!k.road.has(i)) k.road.set(i, t); } else if (k.road.has(i)) { k.crossings.push(t - k.road.get(i)!); k.road.delete(i); }
    const waits = must(world.get(e, og.NavAgent)).heldUntil > time.tick;
    if (waits && !k.waiting.has(i)) k.waiting.set(i, { t, at: `${p.x.toFixed(1)} ${p.z.toFixed(1)}` }); else if (!waits && k.waiting.has(i)) { const w = k.waiting.get(i)!; k.waits.push({ s: t - w.t, at: w.at }); k.waiting.delete(i); }
    const was = k.stood.get(i);
    if (was && (!still || was.state !== r.state)) { k.stands.push({ ...was, s: t - was.t }); k.stood.delete(i); }
    if (still && !k.stood.has(i)) k.stood.set(i, { t, x: p.x, z: p.z, road, corner, state: r.state });
    if (still && corner) (groups[`${Math.round(p.x / 8)}:${Math.round(p.z / 8)}`] ??= []).push(r.state);
    if (out) at.forEach((c, n) => { const x = p.x - c.p.x, z = p.z - c.p.z, along = Math.abs(x * c.x + z * c.z), side = Math.abs(x * c.z - z * c.x); if (along < 2.05 + 0.2 && side < 0.92 + 0.2 && c.v > 0.5) { const id = `${n}/${i}`; inside.add(id); if (!k.hits.has(id)) k.hit.push(`${c.v.toFixed(1)} m/s at ${p.x.toFixed(0)} ${p.z.toFixed(0)}`); } });
  });
  k.hits = inside;
  for (const g of Object.values(groups)) if (g.length >= 3) { const why = [...new Set(g)].sort().join("+"), key = `${g.length} ${why}`; k.crowds[key] = (k.crowds[key] ?? 0) + 0.1; }
});
export default og.game({
  systems: [Kerbs, Doors, Walk, Gait, WheelPoses, Trail, Digest, ...og.systems.interact],
  start(world) {
    must(world.instantiate(must(og.load.scene(world, "base/districts/town")) as never, { name: "town" }));
    const ground = must(world.spawn({ name: "ground", position: { x: 0, y: -0.5, z: 0 } }));
    must(world.insert(ground, og.Collider, { shape: "box", size: { x: 300, y: 1, z: 220 } }));
    const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.45, y: -0.75, z: -0.5 }) }));
    must(world.insert(sun, og.DirectionalLight, { intensity: 3, castShadow: true }));
    must(world.resource(og.RenderSettings)).sky = true;
    roads = must(og.traffic.roads(world, { content: ["base/districts/town"] })) as never;
  },
  commands: {
    /** cars:<count>:<solidWithin>:<box>: on the lanes laid last */
    cars: (world: World, [count, solid, box]: readonly string[]) => {
      const plain = box === "box", get = (n: string) => must(og.load.gltf(world, `base/models/${n}`));
      const body = plain ? [get("box-car")] : PAINT.map((p) => must(og.load.gltf(world, `base/models/car-${p}`))), wheel = get(plain ? "box-wheel" : "wheel"), cabin = plain ? null : get("cabin");
      must(og.traffic.starts(world, roads, { count: Number(count) })).forEach((at, i) => {
        const car = must(world.spawn({ name: `car${i}`, position: { x: at.position.x, y: at.position.y + 0.74, z: at.position.z }, quaternion: at.quaternion }));
        must(world.insert(car, og.RigidBody, { kind: "kinematic", mass: 1390, centerOfMass: { x: 0, y: -0.16, z: 0.08 } }));
        must(world.insert(car, og.Collider, { shape: "box", size: { x: 1.76, y: 0.51, z: 3.5 }, offset: { x: 0, y: 0.085, z: 0.05 }, roundRadius: 0.1, friction: 0.35 }));
        must(world.insert(car, og.Vehicle, { wheelBase: 2.4876, track: 1.69, wheelRadius: 0.325, mountHeight: -0.16, suspensionRest: 0.42, suspensionTravel: 0.25, suspensionStiffness: 28, engineForce: 1500, brakeForce: 2100 }));
        must(world.insert(car, og.Driver, { roads, length: 4.1, width: 1.85, pace: 0.85 + 0.03 * (i % 10), solidWithin: Number(solid ?? 40) }));
        must(world.instantiate(body[(i * 7 + (i >> 2)) % body.length]!, { name: `car${i}/body`, parent: car, position: { x: 0, y: BODY_Y, z: 0 } }));
        if (cabin) must(world.instantiate(cabin, { name: `car${i}/cabin`, parent: car, position: { x: 0, y: BODY_Y, z: 0 } }));
        wheels.push(NAMES.map((n, k) => { const hub = must(world.spawn({ name: `car${i}/${n}` })); must(world.instantiate(wheel, { name: `car${i}/${n}/model`, parent: hub, quaternion: k % 2 === 0 ? { x: 0, y: 0, z: 0, w: 1 } : { x: 0, y: 1, z: 0, w: 0 } })); return hub; }));
        cars.push(car);
      });
    },
    /** left: the town's lanes again, traffic keeping left */
    left: (world: World) => { roads = must(og.traffic.roads(world, { content: ["base/districts/town"], left: true })) as never; },
    /** bridge: apart from the town, a street over another, up and down ramps of 10 % */
    bridge: (world: World) => {
      const X = 400, deck = (z0: number, y0: number, z1: number, y1: number) => {
        const long = Math.hypot(z1 - z0, y1 - y0), quaternion = og.transform.lookAt({ x: 0, y: y1, z: z1 }, { x: 0, y: y0, z: z0 });
        const up = Math.cos(Math.atan2(y1 - y0, z1 - z0)), e = must(world.spawn({ name: `deck${z0}`, position: { x: X, y: (y0 + y1) / 2 - 0.25 / up, z: (z0 + z1) / 2 }, quaternion }));
        must(world.insert(e, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 8, height: 0.5, depth: long })), material: must(og.render.standardMaterial(world, { color: { r: 0.35, g: 0.33, b: 0.3 }, roughness: 0.9 })) }));
        must(world.insert(e, og.Collider, { shape: "box", size: { x: 8, y: 0.5, z: long } }));
      };
      deck(-100, 0, -80, 0); deck(-80, 0, -20, 6); deck(-20, 6, 20, 6); deck(20, 6, 80, 0); deck(80, 0, 100, 0);
      const field = must(world.spawn({ name: "field", position: { x: X, y: -0.55, z: 0 } }));
      must(world.insert(field, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 240, height: 1, depth: 240 })), material: must(og.render.standardMaterial(world, { color: { r: 0.16, g: 0.2, b: 0.1 }, roughness: 1 })) }));
      must(world.insert(field, og.Collider, { shape: "box", size: { x: 240, y: 1, z: 240 } }));
      const low = must(world.spawn({ name: "low", position: { x: X, y: -0.5, z: 0 } }));
      must(world.insert(low, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 220, height: 1, depth: 8 })), material: must(og.render.standardMaterial(world, { color: { r: 0.2, g: 0.2, b: 0.21 }, roughness: 0.9 })) }));
      must(world.insert(low, og.Collider, { shape: "box", size: { x: 220, y: 1, z: 8 } }));
      roads = must(og.traffic.roads(world, { streets: [
        { points: [{ x: X - 105, y: 0, z: 0 }, { x: X + 105, y: 0, z: 0 }] },
        { points: [[0, -98], [0, -80], [6, -20], [6, 20], [0, 80], [0, 98]].map(([y, z]) => ({ x: X, y: y!, z: z! })) },
      ] })) as never;
    },
    /** village: the lanes a terrain's generation laid, on its own ground, instead of the town */
    village: (world: World) => {
      must(world.despawn(world.find("town")!)); must(world.despawn(world.find("ground")!));
      const info = must(og.terrain.load(world, "base/terrain/village")), ground = must(world.spawn({ name: "terrain" }));
      must(world.insert(ground, og.Terrain, { data: info.data }));
      must(world.insert(ground, og.Collider, { shape: "heightfield", mesh: info.geometry }));
      roads = must(og.traffic.roads(world, { content: ["base/terrain/village"], speed: 7 })) as never;
    },
    /** follow:<car>:<metres>:<height>: the camera beside a car as it is now */
    follow: (world: World, a: readonly string[]) => {
      const [i, far, high] = a.map(Number) as [number, number, number], t = must(world.get(cars[i]!, og.Transform)), camera = must(world.resource(og.Camera)), p = t.position, q = t.quaternion;
      const yaw = Math.atan2(2 * (q.x * q.z + q.w * q.y), 1 - 2 * (q.x * q.x + q.y * q.y)) + 0.7;
      camera.position = { x: p.x + Math.sin(yaw) * far, y: p.y + high, z: p.z + Math.cos(yaw) * far }; camera.fov = 45; camera.quaternion = og.transform.lookAt(camera.position, p);
    },
    /** heights: how far the wheels are off what is under them, and which cars are on the deck and under it */
    heights: (world: World) => {
      let most = 0, over = 0, under = 0, tilt = 0;
      for (const c of cars) { const p = must(world.get(c, og.Transform)), w = og.physics.vehicleWheels(world, c); if (!w.ok) continue;
        if (Math.abs(p.position.x - 400) < 5 && Math.abs(p.position.z) < 20) p.position.y > 4 ? over++ : under++;
        const f = w.value[0]!.position, r = w.value[2]!.position; tilt = Math.max(tilt, Math.abs(f.y - r.y));
        for (const k of w.value) { const hit = og.physics.castRay(world, { origin: { x: k.position.x, y: k.position.y + 0.1, z: k.position.z }, direction: { x: 0, y: -1, z: 0 }, maxDistance: 3, filter: { exclude: c } } as never); if (hit.ok && hit.value) most = Math.max(most, Math.abs(hit.value.distance - 0.1 - 0.325)); else most = 99; } }
      console.log(`HEIGHTS off by ${most.toFixed(3)} m, ${over} over ${under} under, tilt ${tilt.toFixed(2)} m`);
    },
    /** clock:<hour at tick 0>:<hours a second> */
    clock: (world: World, [start, speed]: readonly string[]) => {
      Object.assign(must(world.resource(og.DayNight)), { enabled: true, start: Number(start), speed: Number(speed) });
    },
    /** windows:<share>:<brightness>:<red>:<green>:<blue>: the lights in them; windows:off for none */
    windows: (world: World, [share, brightness, r, g, b]: readonly string[]) => {
      const light = must(world.resource(og.WindowLight));
      if (share === "off") { light.enabled = false; return; }
      light.share = Number(share); light.brightness = Number(brightness);
      if (r) light.color = { r: Number(r), g: Number(g), b: Number(b) };
    },
    /** rain:<0 to 2>: how hard, at once */
    rain: (world: World, [much]: readonly string[]) => { Object.assign(must(world.resource(og.Weather)), { kind: "rain", intensity: Number(much), change: 4 }); },
    /** digest:<ticks>: a number of everyone and every door that often */
    digest: (_world: World, [n]: readonly string[]) => { every = Number(n); },
    /** danger:<x>:<z>:<metres>, or danger: alone to end it */
    danger: (world: World, [x, z, far]: readonly string[]) => {
      if (!x) { must(world.despawn(world.find("danger")!)); return; }
      must(world.insert(must(world.spawn({ name: "danger", position: { x: Number(x), y: 0.14, z: Number(z) } })), og.Danger, { radius: Number(far) }));
    },
    /** thresholds: where a step inside each door is, for content/tables/town.ts */
    thresholds: (world: World) => {
      const nav = must(og.nav.load(world, "base/nav/town")).mesh;
      for (const e of must(og.play.entitiesWith(world, "og.Door"))) {
        const at = (x: number, z: number) => must(og.transform.localToWorld(world, e, { x, y: 0, z })), out = at(0.5, 1.4), hinge = at(0, 0), front = at(0, 1);
        // How far in, and how far to either side there, one can walk from before the door.
        const reach = (x: number, z: number) => { const to = at(x, z), way = og.nav.findPath(world, { nav, from: out, to, opensDoors: true }), end = way.ok ? way.value.points.at(-1)! : null; return !!end && Math.hypot(end.x - to.x, end.z - to.z) < 0.2; };
        const inside = at(0.5, -1.3), deep = [1.3, 2, 2.6].filter((z) => reach(0.5, -z)), wide = [-1.4, -0.7, 0, 0.7, 1.4].filter((x) => reach(0.5 + x, -1.3));
        console.log(`DOOR ${JSON.stringify([world.nameOf(e), must(world.get(e, og.Door)).link, +inside.x.toFixed(2), +inside.y.toFixed(2), +inside.z.toFixed(2), +Math.atan2(front.x - hinge.x, front.z - hinge.z).toFixed(3), deep, wide])}`);
      }
    },
    /** residents:<count>:<near>:<pavement>:<seed>: the town's people, whole within <near> metres of a player; `pavement`: they vanish before their doors, which stay shut */
    residents: (world: World, [count, near, pavement, seed]: readonly string[]) => {
      const town = must(og.town.open(world, { spots: [pavement ? "base/tables/pavement" : "base/tables/town"] })), nav = must(og.nav.load(world, "base/nav/town")).mesh;
      if (!pavement) for (const e of must(og.play.entitiesWith(world, "og.Door"))) must(world.set(e, og.Door, { mesh: nav, swing: 1.5 }));
      const looks = Array.from({ length: 10 }, (_, i) => {
        const skeleton = must(og.load.animation(world, `base/models/villager-${i}`)).skeleton, of = (pose: string) => clip(world, skeleton as never, pose);
        return { model: must(og.load.gltf(world, `base/models/villager-${i}`)), skeleton, agree: of(AGREE), look: { idle: of(STAND), walk: of("Walk_Loop"), run: of("Jog_Fwd_Loop"), talk: of(TALK), hiddenIndoors: true, near: Number(near ?? 12) } };
      });
      must(og.town.residents(world, town, { count: Number(count), seed: Number(seed || 1) })).forEach((who) => {
        const { model, skeleton, agree, look } = looks[who.seed % looks.length]!, e = must(world.spawn({ name: `resident/${folk.length}`, position: who.position, quaternion: who.quaternion }));
        must(world.insert(e, og.NavAgent, { nav, radius: 0.3, faceMovement: true, turnSpeed: 6, acceleration: 6 }));
        must(world.insert(e, og.NavFilter, { areaCosts: [1, 3], opensDoors: !pavement })); must(world.insert(e, og.Crowd, {}));
        must(world.insert(e, og.Resident, { town, home: who.home, work: who.work, seed: who.seed, pace: who.pace }));
        must(world.insert(e, og.Model, { asset: model })); must(world.insert(e, og.CrowdAnimation, { skeleton, seed: who.seed, fade: 0.25 }));
        // One in five talks with a hand on the hip: more of them side by side look like copies.
        must(world.insert(e, og.ResidentLook, Math.floor(who.seed / looks.length) % 5 === 2 ? { ...look, talk: agree } : look));
        folk.push(e);
      });
      console.log(`SETTLED ${folk.length}`);
    },
    /** homecoming:<building>:<metres>: who lives there stands that far along the pavement and is sent home */
    homecoming: (world: World, [n, far]: readonly string[]) => {
      const home = must(og.table.row(world, "base/tables/town", `home-${n}`)), door = must(world.get(world.find(`base/districts/town/building-${n}/door-0`)!, og.Transform)) && must(og.transform.localToWorld(world, world.find(`base/districts/town/building-${n}/door-0`)!, { x: 0.5, y: 0, z: 1.8 }));
      folk.filter((e) => must(world.get(e, og.Resident)).home === home).forEach((e, i) => {
        must(world.set(e, og.Transform, { position: { x: door.x + Number(far) + 1.1 * i, y: 0.14, z: door.z + 0.3 * i } })); must(world.set(e, og.Resident, { sent: home }));
      });
    },
    /** outing:<building>: who lives there goes to a meeting place */
    outing: (world: World, [n]: readonly string[]) => {
      const home = must(og.table.row(world, "base/tables/town", `home-${n}`)), corner = must(og.table.row(world, "base/tables/town", "meet-2"));
      for (const e of folk) if (must(world.get(e, og.Resident)).home === home) must(world.set(e, og.Resident, { sent: corner }));
    },
    /** house:<inside>: instead of the town, a house with rooms, its doors shut, who lives there before it on their way to bed, and the camera inside (1) or out (0) */
    house: (world: World, [inside]: readonly string[]) => {
      must(world.despawn(world.find("town")!));
      must(world.instantiate(must(og.load.scene(world, "base/places/house")) as never, { name: "house" }));
      const shut = must(og.play.entitiesWith(world, "og.Door")), nav = must(og.nav.load(world, "base/places/house#nav")).mesh, spots = "base/places/house#spots";
      for (const e of shut) must(world.set(e, og.Door, { open: false }));
      const town = must(og.town.open(world, { spots: [spots] })), front = shut.find((e) => must(world.get(e, og.Door)).swing > 0)!, at = (x: number, y: number, z: number) => must(og.transform.localToWorld(world, front, { x, y, z }));
      const camera = must(world.resource(og.Camera)); camera.position = inside === "1" ? at(1.6, 1.75, -3) : at(2.6, 1.7, 4.2); camera.fov = 62; camera.quaternion = og.transform.lookAt(camera.position, at(0.4, 1.05, inside === "1" ? 0 : -0.2));
      must(og.town.residents(world, town, { count: 2 })).forEach((who, i) => {
        const model = `base/models/villager-${i * 3 + 1}`, skeleton = must(og.load.animation(world, model)).skeleton, of = (pose: string) => clip(world, skeleton as never, pose), stand = at(0.5 + i * 0.5, 0, 3.4 + 1.2 * i);
        const e = must(world.spawn({ name: `resident/${i}`, position: { x: stand.x, y: 0, z: stand.z } }));
        must(world.insert(e, og.NavAgent, { nav, radius: 0.3, faceMovement: true, turnSpeed: 6, acceleration: 6 })); must(world.insert(e, og.NavFilter, { opensDoors: true })); must(world.insert(e, og.Crowd, {}));
        must(world.insert(e, og.Resident, { town, home: who.home, seed: who.seed, pace: who.pace, sent: who.home }));
        must(world.insert(e, og.Model, { asset: must(og.load.gltf(world, model)) })); must(world.insert(e, og.CrowdAnimation, { skeleton, seed: who.seed, fade: 0.25 }));
        must(world.insert(e, og.ResidentLook, { idle: of(STAND), walk: of("Walk_Loop"), run: of("Jog_Fwd_Loop"), talk: of(TALK), near: 30 }));
        folk.push(e);
      });
      console.log(`HOUSE ${shut.length} doors ${folk.length} residents`);
    },
    /** census: the hour, and what how many do */
    census: (world: World) => {
      const n: Record<string, number> = {}, add = (k: string) => { n[k] = (n[k] ?? 0) + 1; }; let whole = 0, seen = 0, stuck = 0;
      for (const e of folk) { const r = must(world.get(e, og.Resident)); add(r.state); add(`why ${r.reason}`); if (must(world.get(e, og.ResidentLook)).whole) whole++; if (must(world.get(e, og.Model)).visible) seen++; if (must(world.get(e, og.NavAgent)).status === 3) stuck++; }
      console.log(`CENSUS ${og.atmosphere.timeOfDay(world).toFixed(2)} h ${JSON.stringify(n)} outdoors ${seen} whole ${whole} without a path ${stuck} gave up ${folk.filter((e) => must(world.get(e, og.Resident)).refused).length} at a door ${folk.filter((e) => must(world.get(e, og.NavAgent)).status === 6).length} doors open ${must(og.play.entitiesWith(world, "og.Door")).filter((e) => must(world.get(e, og.Door)).open).length} held ${folk.reduce((n, e) => n + must(world.get(e, og.Resident)).doors.length, 0)}`);
    },
    /** kerbs: begin to watch them; again: what has been seen since */
    kerbs: (world: World) => {
      const k = kerbs; if (!k.on) { k.on = true; return; }
      const t = must(world.resource(og.Time)).elapsed, span = (v: number[]) => { const s = [...v].sort((a, b) => a - b), q = (f: number) => (s[Math.min(s.length - 1, Math.floor(f * s.length))] ?? 0).toFixed(1); return `${s.length} times, median ${q(0.5)} p95 ${q(0.95)} most ${q(1)} s, over 4 s ${s.filter((x) => x > 4).length}`; };
      const all = [...k.stands, ...[...k.stood.values()].map((w) => ({ ...w, s: t - w.t }))].filter((w) => w.s >= 0.3);
      console.log(`KERBS ${og.atmosphere.timeOfDay(world).toFixed(2)} h over ${(t - k.from).toFixed(0)} s`);
      for (const state of ["going", "there", "talking", "attending", "idle"]) for (const corner of [true, false]) { const w = all.filter((x) => x.state === state && x.corner === corner); if (w.length) console.log(`KERBS still ${state} ${corner ? "at a junction" : "elsewhere"}: ${span(w.map((x) => x.s))}, in the roadway ${w.filter((x) => x.road).length}`); }
      console.log(`KERBS groups of 3 and more at a junction, seconds: ${JSON.stringify(Object.fromEntries(Object.entries(k.crowds).map(([n, s]) => [n, +s.toFixed(1)])))}`);
      const waits = [...k.waits, ...[...k.waiting.values()].map((w) => ({ s: t - w.t, at: w.at }))];
      console.log(`KERBS waits for cars: ${span(waits.map((w) => w.s))} ${waits.sort((a, b) => b.s - a.s).slice(0, 6).map((w) => `${w.s.toFixed(1)} at ${w.at}`).join("; ")}`);
      console.log(`KERBS in the roadway: ${span(k.crossings)}`);
      console.log(`KERBS cars held by someone: ${span([...k.holds, ...[...k.held.values()].map((h) => t - h)])}`);
      console.log(`KERBS cars through people: ${k.hit.length} ${k.hit.slice(0, 12).join("; ")}`);
      all.filter((w) => w.state === "going").sort((a, b) => b.s - a.s).slice(0, 8).forEach((w) => console.log(`KERBS long ${w.s.toFixed(1)} s at ${w.x.toFixed(1)} ${w.z.toFixed(1)}${w.road ? " in the roadway" : ""}`));
    },
    /** late: who is on the way, how far from there, and how their agent does */
    late: (world: World) => {
      for (const e of folk) { const r = must(world.get(e, og.Resident)); if (r.state !== "going") continue; const n = must(world.get(e, og.NavAgent)), p = must(world.get(e, og.Transform)).position;
        console.log(`LATE ${folk.indexOf(e)} left ${Math.hypot(n.target.x - p.x, n.target.z - p.z).toFixed(2)} at ${p.x.toFixed(1)} ${p.y.toFixed(2)} ${p.z.toFixed(1)} to ${n.target.x.toFixed(1)} ${n.target.z.toFixed(1)} status ${n.status} speed ${Math.hypot(n.velocity.x, n.velocity.z).toFixed(2)} spot ${r.spot}`);
        if (Math.hypot(n.target.x - p.x, n.target.z - p.z) > 2 && Math.hypot(n.velocity.x, n.velocity.z) < 0.1) {
          const path = og.nav.pathOf(world, e), by = folk.filter((o) => o !== e).map((o) => ({ o, q: must(world.get(o, og.Transform)).position })).filter(({ q }) => Math.hypot(q.x - p.x, q.z - p.z) < 2).map(({ o, q }) => `${folk.indexOf(o)} ${q.x.toFixed(2)} ${q.z.toFixed(2)} ${must(world.get(o, og.Resident)).state} ${must(world.get(o, og.NavAgent)).status}`);
          console.log(`  STUCK at ${p.x.toFixed(3)} ${p.z.toFixed(3)} path ${JSON.stringify(path && path.points.slice(0, 4).map((c) => [+c.x.toFixed(2), +c.z.toFixed(2)]))} by ${JSON.stringify(by)}`);
        } }
    },
    /** trail:<resident>:<metres behind>:<height>, or trail: alone to stop */
    trail: (_world: World, [i, far, high]: readonly string[]) => { trail = i ? { of: folk[Number(i)]!, far: Number(far), high: Number(high), side: 0.35, clear: 0, yaw: null, reach: Number(far) } : null; },
    /** walkers: three who cross the street west of the middle junction */
    walkers: (world: World) => {
      ["oil", "cotton", "tight"].forEach((n, i) => {
        const x = [-43.4, -42.2, -44.6][i]!, e = must(world.instantiate(must(og.load.gltf(world, `base/models/${n}`)), { name: `walker${i}`, position: { x, y: 0.14, z: -4.6 } }));
        const skeleton = must(og.load.animation(world, `base/models/${n}`)).skeleton;
        must(world.insert(e, og.Skeleton, { asset: skeleton }));
        must(world.insert(e, og.AnimationPlayer, { clip: clip(world, skeleton as never, STAND), fade: 0.25 }));
        must(world.insert(e, og.NavAgent, { speed: 1.35, radius: 0.3, faceMovement: true, seeking: false } as never));
        walkers.push({ e, a: [x, -4.6], b: [x + 0.4, 4.6] });
      });
    },
    /** player:<x>:<z>:<y>: someone standing there, near whom cars are solid */
    player: (world: World, [x, z, y]: readonly string[]) => {
      const e = must(world.spawn({ name: "player", position: { x: Number(x), y: Number(y ?? 1.1), z: Number(z) } }));
      must(world.insert(e, og.Collider, { shape: "capsule", radius: 0.35, height: 1.8 }));
      must(world.insert(e, og.CharacterController, {}));
    },
    /** look:<x>:<y>:<z>:<at x>:<at y>:<at z>:<fov> */
    look: (world: World, a: readonly string[]) => {
      const [x, y, z, u, v, w, fov] = a.map(Number) as [number, number, number, number, number, number, number], camera = must(world.resource(og.Camera));
      camera.position = { x, y, z }; camera.fov = fov; camera.quaternion = og.transform.lookAt({ x, y, z }, { x: u, y: v, z: w });
    },
    /** jam: each car's lane, place, speed and slope */
    jam: (world: World) => {
      cars.forEach((c, i) => { const d = must(world.get(c, og.Driver)), t = must(world.get(c, og.Transform)), p = t.position, q = t.quaternion, up = 2 * (q.y * q.z - q.w * q.x), v = must(world.get(c, og.Vehicle)) as never as Record<string, number>;
        console.log(`JAM ${i} ${d.state} lane ${d.lane} from ${d.from} to ${d.to} along ${d.along.toFixed(1)} speed ${d.speed.toFixed(2)} waited ${d.waitedTicks} at ${p.x.toFixed(1)} ${p.y.toFixed(2)} ${p.z.toFixed(1)} yaw ${Math.atan2(2 * (q.x * q.z + q.w * q.y), 1 - 2 * (q.x * q.x + q.y * q.y)).toFixed(2)} nose ${(-up).toFixed(2)} off ${Math.hypot(d.offset.x, d.offset.z).toFixed(2)} gas ${v.throttle?.toFixed(2)} brake ${v.brake?.toFixed(2)} steer ${v.steer?.toFixed(2)}`); });
    },
    /** tally: what the drivers do, and how many are solid */
    tally: (world: World) => {
      const n: Record<string, number> = {}; let speed = 0;
      for (const c of cars) { const d = must(world.get(c, og.Driver)); n[d.state] = (n[d.state] ?? 0) + 1; speed += d.speed; const k = must(world.get(c, og.RigidBody)).kind; n[k] = (n[k] ?? 0) + 1; }
      let left = 0, right = 0;
      for (const c of cars) { const { position: p, quaternion: q } = must(world.get(c, og.Transform)), fx = 2 * (q.x * q.z + q.w * q.y), fz = 1 - 2 * (q.x * q.x + q.y * q.y); if (Math.abs(p.z) < 3.4 && Math.abs(fx) > 0.99 && Math.abs(p.x) < 130) p.z * fx > 0 ? right++ : left++; void fz; }
      console.log(`TALLY left ${left} right ${right} ${JSON.stringify(n)} mean ${(speed / cars.length).toFixed(2)} m/s`);
    },
  },
} as never);
