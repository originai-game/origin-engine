// One host per process: a physics scene (a static floor, a ramp, 64 boxes and
// spheres dropped from Rng-chosen poses, a kinematic paddle moved by a
// system, a sensor counting entries and what is inside it, three wheels in gear
// whose drive breaks at tick 300) advanced --ticks fixed steps on the host
// named by --host. Prints JSON { host, tick, hash, ... } for hosts.test.ts.
//
//   bun tests/support/physics-hash.ts --host node|web|lanes [--ticks 600] [--profile 3d|2d]
//       [--bodies N] [--snapshot] [--threads N] [--restore <file>]
//       [--dir <bound module directory>] [--modules physics,nav]
//
// --bodies: the dropped bodies, 64 by default; past 64 each further 64 drop
// the same way beside the first, 9 m further out on alternate sides.
//
// lanes: the lanes module (wasm atomics and the publish members, beside
// the publish module in dist/web-publish), on --threads Workers when given
// (wasm-bindgen-rayon's pool), else on the engine thread alone. A publish
// module has no world dump, so its hash is empty and --snapshot (the
// world's snapshot, which every host writes alike) is what is compared.
// --restore: the native host restores that snapshot after loading the scene
// and prints the restored world's hash instead of stepping.

import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { Entity, og, defineComponent, defineResource, defineSystem, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { createEngine, type GameToken } from "../../src/runtime.ts";
import { decodeWire } from "../../src/runtime/wire.ts";
import { interactions, sampleInteractions } from "./physics-interactions.ts";

const argv = process.argv.slice(2);
const opt = (name: string, fallback: string) => {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1]! : fallback;
};
const which = opt("--host", "node");
const ticks = Number(opt("--ticks", "600"));
const profile = opt("--profile", "3d") as "2d" | "3d";
const threads = argv.includes("--threads") ? Number(opt("--threads", "0")) : undefined;
const restore = argv.includes("--restore") ? opt("--restore", "") : "";
const bodies = Number(opt("--bodies", "64"));
const mixed = argv.includes("--interactions");
const pkg = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const root = mixed && profile === "3d" ? join(pkg, "tests/fixtures/lane-panic") : "";
function mount(glue: { og_web_put_file(path: string, data: Uint8Array): void }) {
  if (!root) return;
  for (const file of ["bundle.ogb", "base/models/walker.ogb", "base/models/walker.anim.ogb"]) {
    const path = join(root, "cooked", file);
    glue.og_web_put_file(path.replaceAll("\\", "/"), readFileSync(path));
  }
}
let lanesReport: ((engine: number) => Uint8Array) | null = null;

if (which === "node") {
  const { loadNativeHost } = await import("../../src/node/index.ts");
  loadNativeHost();
} else if (which === "lanes") {
  const dir = argv.includes("--dir") ? opt("--dir", "") : join(pkg, "dist", "web-publish");
  const { loadWebHost } = await import("../../src/web/host.ts");
  const glue = await import(join(dir, "origin-engine-lanes.js"));
  await loadWebHost(glue, readFileSync(join(dir, "origin-engine-lanes_bg.wasm")), threads);
  mount(glue);
  lanesReport = glue.og_web_lanes;
} else {
  const { loadWebHost } = await import("../../src/web/host.ts");
  const directory = which === "publish" ? "web-publish" : "web";
  const dir = argv.includes("--dir") ? opt("--dir", "") : join(pkg, "dist", directory);
  const glue = await import(join(dir, "origin-engine.js"));
  await loadWebHost(glue, readFileSync(join(dir, "origin-engine_bg.wasm")));
  mount(glue);
}

const Tally = defineResource("PhTally", { entered: u32(), started: u32(), contacts: u32(), inside: u32(), sensor: Entity() });
const PaddleTag = defineComponent("PhPaddle", { lane: u32() });

/** The paddle sweeps back and forth along x: velocity only, no trigonometry. */
const Paddle = defineSystem("PhPaddleMove", { reads: [PaddleTag], writes: [og.Velocity] }, (q, time) => {
  for (const a of q.archetypes()) {
    const v = a.column(og.Velocity).linear;
    const dir = Math.floor(time.tick / 120) % 2 === 0 ? 2 : -2;
    for (let i = 0; i < a.count; i++) v[i * 3] = dir;
  }
});

/** The driving wheel's joint breaks at tick 300; what followed it turns on by itself. */
const DriveTag = defineComponent("PhDrive", { at: u32() });
const LetGo = defineSystem("PhLetGo", { reads: [DriveTag], writes: [og.Joint] }, (q, time) => {
  for (const a of q.archetypes()) {
    const at = a.column(DriveTag).at;
    const broken = a.column(og.Joint).broken;
    for (let i = 0; i < a.count; i++) if (time.tick === at[i]) broken[i] = 1;
  }
});

/** Counts the events physics sent last tick, read inside a system, and adds up the sensor's contents every tick. */
const Count = defineSystem("PhCount", { reads: [og.SensorEntered, og.CollisionStarted, og.Contact, og.SurfaceContact], writes: [Tally] }, (_q, _t, world) => {
  const t = world.resource(Tally);
  if (!t.ok) return;
  const inside = og.physics.sensorContents(world, t.value.sensor);
  if (!inside.ok) throw new Error(inside.reason);
  t.value.inside += inside.value.length;
  const entered = world.events(og.SensorEntered).length;
  const started = world.events(og.CollisionStarted).length;
  const contacts = world.events(og.SurfaceContact).reduce((n, c) => n + 1 + c.merged, 0);
  if (contacts) t.value.contacts += contacts;
  if (entered) t.value.entered += entered;
  if (started) t.value.started += started;
});

function scene(world: World): void {
  if (mixed) interactions(world, profile === "2d");
  const floor = world.spawn({ name: "floor", position: { x: 0, y: -0.5, z: 0 } });
  if (!floor.ok) throw new Error(floor.reason);
  // 200 m across: the paddle really sweeps since the kinematic rule (a
  // kinematic body with a Velocity moves by it), and a body it flings must
  // still land on the floor for the settle check below. Wider when
  // --bodies drops some further out.
  world.insert(floor.value, og.Collider, { shape: "box", size: { x: Math.max(200, 10 * Math.ceil(bodies / 64)), y: 1, z: 200 } });
  const ramp = world.spawn({ name: "ramp", position: { x: -3, y: 1, z: 0 }, quaternion: { x: 0, y: 0, z: 0.2588, w: 0.9659 } });
  if (!ramp.ok) throw new Error(ramp.reason);
  world.insert(ramp.value, og.Collider, { shape: "box", size: { x: 6, y: 0.4, z: 4 } });
  const paddle = world.spawn({ name: "paddle", position: { x: 0, y: 0.5, z: 2 } });
  if (!paddle.ok) throw new Error(paddle.reason);
  world.insert(paddle.value, og.RigidBody, { kind: "kinematic" });
  world.insert(paddle.value, og.Velocity);
  world.insert(paddle.value, PaddleTag);
  world.insert(paddle.value, og.Collider, { shape: "box", size: { x: 1, y: 1, z: 3 } });
  const sensor = world.spawn({ name: "sensor", position: { x: 3, y: 0.5, z: 0 } });
  if (!sensor.ok) throw new Error(sensor.reason);
  world.insert(sensor.value, og.Collider, { shape: "box", size: { x: 2, y: 1, z: 6 }, sensor: true });
  const part = (name: string, x: number, kind: "fixed" | "dynamic") => {
    const e = world.spawn({ name, position: { x, y: 30, z: 0 } });
    if (!e.ok) throw new Error(e.reason);
    world.insert(e.value, og.RigidBody, { kind });
    world.insert(e.value, og.Collider, { shape: "box", size: { x: 1, y: 1, z: 0.2 } });
    return e.value;
  };
  const frame = part("frame", 0, "fixed");
  let last = frame;
  for (const [i, name] of ["drive", "idler", "wheel"].entries()) {
    const x = 2 * i - 5;
    const e = part(name, x, "dynamic");
    const hinge = { kind: "revolute", other: frame, otherAnchor: { x, y: 0, z: 0 }, axis: { x: 0, y: 0, z: 1 }, multibody: true } as const;
    world.insert(e, og.Joint, i === 0 ? { ...hinge, motor: "velocity", motorTarget: 2 } : { ...hinge, follow: last, ratio: -0.7 });
    if (i === 0) world.insert(e, DriveTag, { at: 300 });
    last = e;
  }
  const tally = world.resource(Tally);
  if (!tally.ok) throw new Error(tally.reason);
  tally.value.sensor = sensor.value;
  const rng = world.resource(og.Rng);
  if (!rng.ok) throw new Error(rng.reason);
  for (let i = 0; i < bodies; i++) {
    const g = Math.floor(i / 64);
    const out = Math.ceil(g / 2) * 9 * (g % 2 ? 1 : -1);
    const e = world.spawn({
      name: `body-${i}`,
      position: { x: rng.value.range(-4, 4) + out, y: 2 + (i % 64) * 0.4, z: profile === "2d" ? 0 : rng.value.range(-2, 2) },
    });
    if (!e.ok) throw new Error(e.reason);
    world.insert(e.value, og.RigidBody, { linearDamping: 0.05 });
    world.insert(e.value, og.Collider, i % 2 ? { shape: "sphere", radius: 0.35, restitution: 0.3 } : { shape: "box", size: { x: 0.6, y: 0.6, z: 0.6 } });
  }
}

const game = og.game({ tick: 60, seed: 11, resources: [Tally], systems: [Paddle, LetGo, Count], start: scene }) as unknown as GameToken;
const created = createEngine(game, profile === "2d" ? { project: { profile: "2d" } } : root ? { root } : {});
if (!created.ok) {
  // The refusal itself is the answer when the module lacks the profile.
  console.log(JSON.stringify({ host: which, profile, refused: created.reason }));
  process.exit(0);
}
const engine = created.value;
if (restore) {
  const r = engine.world.restore(readFileSync(restore, "utf8"));
  if (!r.ok) throw new Error(r.reason);
  console.log(JSON.stringify({ host: which, profile, restored: { tick: engine.world.tick, hash: engine.hash() } }));
  process.exit(0);
}
const publish = which === "lanes" || which === "publish";
const hashAtLoad = publish ? "" : engine.hash();
const t0 = performance.now();
let samples;
if (mixed) {
  const world = engine.world;
  const advanceTo = (until: number) => {
    const hashes: string[] = [];
    while (world.tick < until) {
      const next = engine.advance(1);
      if (!next.ok) throw new Error(next.reason);
      const state = world.snapshot();
      if (!state.ok) throw new Error(state.reason);
      hashes.push(createHash("sha256").update(state.value).digest("hex"));
    }
    return hashes;
  };
  const first = advanceTo(24);
  const ground = world.get(world.find("ground")!, og.Collider);
  if (!ground.ok) throw new Error(ground.reason);
  const edit = og.voxels.set(world, ground.value.mesh, { x: 16, y: 0, z: 0, value: 7 });
  if (!edit.ok) throw new Error(edit.reason);
  // Save before the dirty chunk has been rebuilt, during active contacts.
  const save = world.snapshot();
  if (!save.ok) throw new Error(save.reason);
  const finish = () => {
    // Only the replay snapshot carries og.WorldRestored for this one tick.
    // Compare its physics here and both snapshot digests across hosts.
    const [next] = advanceTo(25);
    const immediate = sampleInteractions(world, profile === "2d");
    const contact = advanceTo(28);
    // A 3D droplet can roll off a taut line after it first lands.
    const landing = sampleInteractions(world, profile === "2d").drops;
    const hashes = [...contact, ...advanceTo(ticks)];
    return { next, state: { immediate, hashes, landing, ...sampleInteractions(world, profile === "2d") } };
  };
  const original = finish();
  const resumed = world.restore(save.value);
  if (!resumed.ok) throw new Error(resumed.reason);
  const replay = finish();
  if (JSON.stringify(original.state) !== JSON.stringify(replay.state)) {
    throw new Error(`${which} ${profile} diverged after restoring tick 24`);
  }
  samples = { ...original.state, hashes: [...first, original.next, ...original.state.hashes], restoredNext: replay.next };
} else {
  const advanced = engine.advance(ticks);
  if (!advanced.ok) throw new Error(advanced.reason);
}
const ms = performance.now() - t0;
const dump = publish ? { hash: "", entities: 0 } : (engine.probe.dump({ what: "world" }) as { hash: string; entities: number });
const snapshot = argv.includes("--snapshot") ? engine.world.snapshot() : null;
if (snapshot && !snapshot.ok) throw new Error(snapshot.reason);
const body = engine.world.get(engine.world.find("body-63")!, og.Transform);
const wheels = ["drive", "idler", "wheel"].map((name) => {
  const j = engine.world.get(engine.world.find(name)!, og.Joint);
  return j.ok ? { value: j.value.value, broken: j.value.broken } : null;
});
const tally = engine.world.resource(Tally);
const touching = og.physics.contacts(engine.world, engine.world.find("floor")!);
if (!touching.ok) throw new Error(touching.reason);
console.log(
  JSON.stringify({
    host: which,
    profile,
    samples,
    tick: engine.world.tick,
    hash: dump.hash,
    hashAtLoad,
    entities: dump.entities,
    wheels,
    touching: touching.value,
    body63: body.ok ? body.value.position : null,
    tally: tally.ok ? { entered: tally.value.entered, started: tally.value.started, contacts: tally.value.contacts, inside: tally.value.inside } : null,
    advanceMs: +ms.toFixed(2),
    ...(snapshot ? { snapshot: snapshot.value } : {}),
    ...(lanesReport ? { lanes: decodeWire(lanesReport(engine.id)) } : {}),
    ...(which === "publish" || which === "lanes" ? { modules: [] } : {}),
  }),
);
// The lanes glue's wasm-bindgen-rayon snippet listens for a pool Worker's
// init message on the global scope, which keeps bun's event loop alive.
process.exit(0);
