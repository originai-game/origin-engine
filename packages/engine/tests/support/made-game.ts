// Two seats whose orders make assets in the tick they act on (made-in-tick.test.ts). In
// rollback an order arrives after the tick it is for ran without it, so that tick made one
// asset fewer than it then does, and what every eighth tick makes of the orders so far was
// something else. Every other tick rewrites a geometry and an instance set that stand from
// the start, whatever the orders were. Between ticks each peer frees what it once made and
// nothing names now.
import { og, defineComponent, defineResource, defineSystem, f32, f64, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const Cursor = defineComponent("Cursor", { player: u32(), tick: u32(), x: f32(), y: f32() });
const Order = defineComponent("Order", { player: u32(), width: f32() });
/** A box `width` wide over a terrain `ground` high, made at tick `at`. */
const Built = defineComponent("Built", { at: u32(), width: f32(), ground: f32() });
const wedge = (width: number) => ({ positions: new Float32Array([-width, 0, -1, width, 0, -1, 0, 0, 1]), indices: new Uint32Array([0, 2, 1]) });
/** One instance standing at `x`, as og.procgen.place writes them. */
export function standing(x: number): Uint8Array {
  const v = new DataView(new ArrayBuffer(32));
  v.setFloat32(0, x, true);
  v.setInt16(18, 32767, true);
  for (const k of [20, 22, 24]) v.setUint16(k, 0x3c00, true);
  return new Uint8Array(v.buffer);
}
const Tally = defineResource("Tally", { built: u32(), orders: u32(), dug: u32(), sum: f32(), handles: f32(), reach: f64(), posts: f64() });

/** Every handle this peer was ever given: in the world's final past, or not. */
const given = new Map<number, "box" | "ground">();
const freed = { box: 0, ground: 0 };

const Give = defineSystem("Give", { reads: [og.Lockstep] }, (_q, time, world) => {
  const lock = must(world.resource(og.Lockstep)), t = time.tick;
  if (!lock.running || t < 60) return;
  must(og.net.submitInput(world, Cursor, { x: 0, y: 0 }));
  if (t >= 100 && t < 400 && (t + lock.localPlayer * 2) % 12 === 0) must(og.net.command(world, Order, { width: 1 + (t % 7) * 0.25 }));
});

const Build = defineSystem("Build", { writes: [Built, Tally, og.Transform, og.Mesh, og.Terrain, og.Collider] }, (q, time, world) => {
  const tally = must(world.resource(Tally));
  const build = (width: number) => {
    const x = 20 * (tally.built++ % 40), y = tally.orders * 0.5;
    const geometry = must(og.render.boxGeometry(world, { width }));
    const material = must(og.render.standardMaterial(world, { roughness: 1 / width }));
    const ground = must(og.terrain.create(world, { size: { x: 8, y: 8 }, columns: 5, rows: 5, heights: new Float32Array(25).fill(y) }));
    given.set(geometry, "box").set(ground.data, "ground");
    tally.handles = (tally.handles * 3 + (geometry % 65536)) % 65521;
    const box = must(world.spawn({ position: { x, y: 20, z: 0 } }));
    must(world.insert(box, og.Mesh, { geometry, material }));
    must(world.insert(box, og.Collider, { shape: "convex", mesh: geometry }));
    must(world.insert(box, og.Terrain, { data: ground.data }));
    must(world.insert(box, Built, { at: time.tick, width, ground: y }));
  };
  for (const o of must(og.net.commands(world, Order))) {
    tally.orders++;
    build(o.width + o.player);
  }
  // From when both are in the run: a peer that joins takes the world, not what was rewritten before.
  if (time.tick >= 60 && time.tick % 2 === 0) {
    const width = 1 + ((time.tick / 2) % 5) * 0.5;
    must(og.render.updateGeometry(world, tally.reach as never, wedge(width)));
    must(og.terrain.updateInstances(world, tally.posts as never, standing(width)));
  }
  if (time.tick >= 60 && time.tick < 420 && time.tick % 8 === 0) build(1 + tally.orders * 0.125);
  for (const a of q.archetypes()) {
    const b = a.column(Built);
    for (let i = 0; i < a.count; i++) {
      const e = a.entity(i), age = time.tick - b.at[i]!, data = must(world.get(e, og.Terrain)).data;
      if (age === 3 && tally.orders % 4 >= 2) {
        must(og.terrain.edit(world, data, { center: { x: 0, y: 0, z: 0 }, radius: 3, strength: 1, mode: "lower" }));
        tally.dug++;
      }
      if (age === 5) tally.sum += must(og.terrain.sample(world, { data, x: 0, z: 0 })).height;
      if (age === 40) world.despawn(e);
    }
  }
});

/** What collides is what was made: a ray down past each box's own edge. */
const Touch = defineSystem("Touch", { reads: [Built, og.Transform], writes: [Tally] }, (q, time, world) => {
  const tally = must(world.resource(Tally));
  const met = (x: number, z: number) => must(og.physics.castRay(world, { origin: { x, y: 9, z }, maxDistance: 20 })) !== null;
  for (let k = 0; k < 8; k++) tally.sum = (tally.sum * 3 + (met(k * 0.5, -100.9) ? 2 : 0) + (met(k * 0.5, -200) ? 1 : 0)) % 65521;
  for (const a of q.archetypes()) {
    const b = a.column(Built), at = a.column(og.Transform);
    for (let i = 0; i < a.count; i++) if (time.tick - b.at[i]! === 6) {
      const edge = at.position[i * 3]! + b.width[i]! / 2;
      for (const x of [edge - 0.05, edge + 0.05]) tally.sum += must(og.physics.castRay(world, { origin: { x, y: 30, z: 0 }, maxDistance: 12 })) === null ? 1 : 100;
    }
  }
});

function start(world: World): void {
  must(og.net.shape(world, { input: Cursor, command: Order, maxCommands: 4 }));
  const lock = must(world.resource(og.Lockstep));
  lock.enabled = true;
  lock.players = 2;
  lock.hashEveryTicks = 10;
  lock.stallTimeoutMs = 0;
  const tally = must(world.resource(Tally));
  tally.reach = must(og.render.bufferGeometry(world, { ...wedge(1), dynamic: true, physics: true })) as number;
  tally.posts = must(og.terrain.createInstances(world, standing(0))) as number;
  must(world.insert(must(world.spawn({ position: { x: 0, y: 0, z: -100 } })), og.Collider, { shape: "trimesh", mesh: tally.reach as never }));
  must(world.insert(must(world.spawn({ position: { x: 0, y: 0, z: -200 } })), og.Collider, { shape: "sphere", radius: 0.3, instances: tally.posts as never }));
  for (const player of [0, 1]) must(world.insert(must(world.spawn({ name: `cursor-${player}` })), Cursor, { player }));
}

/** Between ticks: frees whatever no record names; a refusal keeps it. */
export function between(world: World): void {
  for (const [handle, kind] of given) {
    const done = kind === "box" ? og.render.destroyGeometry(world, handle as never) : og.terrain.destroy(world, handle as never);
    if (!done.ok) continue;
    given.delete(handle);
    freed[kind]++;
  }
}

export default og.game({
  tick: 60,
  seed: 1,
  resources: [Tally],
  systems: [Give, Build, Touch],
  start,
  commands: {
    rollback: (world, args) => {
      const lock = must(world.resource(og.Lockstep));
      lock.mode = "rollback";
      lock.maxPredictionTicks = Number(args[0] ?? 8);
    },
  },
  facts: (world) => {
    const t = must(world.resource(Tally));
    return { built: t.built, orders: t.orders, dug: t.dug, sum: t.sum, handles: t.handles, freed };
  },
});
