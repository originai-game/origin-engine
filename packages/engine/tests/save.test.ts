// A game's saves on the native host (World.snapshot, World.restore), and the
// same save on both hosts (tests/support/save-round.ts, one process per host).
//
// Ways it could fail, and the test that catches each:
// - a restore does not bring the world back exactly (the hash differs), or
//   the restored world does not go on as the saved one did → "a save
//   restored between ticks hashes as the saved world …"
// - inside a system the snapshot panics on the system's own columns, the
//   restore lands mid-tick, the restored world runs the saving tick's
//   systems before the saver again (meridian-loop FINDINGS #12), or a bad
//   save is not refused at the call →
//   "inside a system a snapshot is taken at once and a restore waits …"
// - the session goes back with the save (the player's volume, the probe's
//   scheduled steps jumping with og.Time) → "a restore keeps the session …"
// - `{ session: true }` keeps the host's input instead of the save's, so a
//   key held at the save is not held after it (and the hash differs), or
//   the default leaves the save's input behind → "a restore with session
//   takes the save's input …"
// - the text is not what the docs say, or garbage is restored → "a save is
//   text …"
// - the hosts write different saves for one world, or one host's save does
//   not restore on the other to the same hash, or a publish build lacks it →
//   "one world saves to the same text on both hosts …"
// - one game's records reach another game's world in the same process (a
//   test file's resource in every later file's snapshots and hashes) →
//   "a world holds only its own game's records …"
import { beforeAll, expect, test } from "bun:test";
import { og, defineComponent, defineResource, defineSystem, f32, u32 } from "@origingame/engine";
import type { Entity, World } from "@origingame/engine";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type Engine, type GameToken } from "../src/runtime.ts";
import { webBuildReason } from "./support/web-build.ts";

const STALE_WASM = (await webBuildReason()) !== null;
const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");
// A landing's gate builds no publish or lanes module (OG_WASM_VARIANTS=dev):
// what loads one skips there and runs in the full lane
// and release packing.
const NO_PUBLISH_WASM = await webBuildReason("web-publish");

declare const Bun: {
  spawnSync(cmd: string[], o: { cwd: string }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
};

const SvPos = defineComponent("SvPos", { x: f32(), v: f32(1) });
const SvRun = defineResource("SvRun", { coins: u32(), marker: u32(), saveAt: u32(), loadAt: u32() });

let saved: string | null = null;
let bad = "";
let refusals: string[] = [];

// Moves every SvPos and draws coins from og.Rng: a world whose next ticks depend on all of it.
const SvMove = defineSystem("SvMove", { writes: [SvPos, SvRun, og.Rng] }, (q, time, world) => {
  for (const a of q.archetypes()) {
    const p = a.column(SvPos);
    for (let i = 0; i < a.count; i++) p.x[i] = p.x[i]! + p.v[i]! * time.dt;
  }
  const run = world.resource(SvRun);
  const rng = world.resource(og.Rng);
  if (run.ok && rng.ok) run.value.coins += rng.value.integer(0, 3);
});

// Saves and loads at the ticks SvRun names (0: never), from inside a system (as a game's lantern or Continue button would).
const SvSaveLoad = defineSystem("SvSaveLoad", { reads: [SvPos], writes: [SvRun], after: ["SvMove"] }, (q, time, world) => {
  for (const a of q.archetypes()) a.column(SvPos); // holds its columns while it saves
  const run = world.resource(SvRun);
  if (!run.ok) return;
  if (run.value.saveAt > 0 && run.value.saveAt === time.tick) {
    const s = world.snapshot();
    if (!s.ok) throw new Error(s.reason);
    saved = s.value;
  }
  if (run.value.loadAt > 0 && run.value.loadAt === time.tick && saved) {
    const refused = world.restore(bad);
    if (!refused.ok) refusals.push(refused.reason);
    const r = world.restore(saved);
    if (!r.ok) throw new Error(r.reason);
  }
});

const spawn = (world: World) => {
  for (let i = 0; i < 3; i++) {
    const e = world.spawn({ name: `sv-${i}` });
    if (!e.ok) throw new Error(e.reason);
    world.insert(e.value, SvPos, { x: i, v: i + 1 });
  }
};

const game = og.game({ tick: 60, seed: 11, systems: [SvMove, SvSaveLoad], resources: [SvRun], start: spawn });

function start(): Engine {
  const r = createEngine(game as unknown as GameToken);
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function run(engine: Engine): { coins: number; marker: number; saveAt: number; loadAt: number } {
  const r = engine.world.resource(SvRun);
  if (!r.ok) throw new Error(r.reason);
  return r.value as never;
}

function x(engine: Engine, name: string): number {
  const got = engine.world.get(engine.world.find(name) as Entity, SvPos);
  if (!got.ok) throw new Error(got.reason);
  return (got.value as { x: number }).x;
}

beforeAll(() => {
  loadNativeHost();
});

test("resetWorld validates before despawning, keeps the tick and replays the seed", () => {
  const engine = start();
  try {
    const w = engine.world;
    engine.advance(12);
    const first = run(engine).coins;
    run(engine).marker = 42;
    expect(og.resetWorld(w, [SvRun, og.Time]).ok).toBeFalse();
    expect(w.find("sv-2")).not.toBeNull();
    expect(run(engine).marker).toBe(42);
    expect(og.resetWorld(w, [SvRun]).ok).toBeTrue();
    expect(w.find("sv-2")).toBeNull();
    expect(w.tick).toBe(12);
    expect(run(engine).marker).toBe(0);
    spawn(w);
    engine.advance(12);
    expect(run(engine).coins).toBe(first);
    expect(og.resetWorld(w, []).ok).toBeTrue();
    expect(run(engine).coins).toBe(first);
  } finally {
    engine.destroy();
  }
});

test("resetWorld blows the wind's gusts from their start again, and leaves still air alone", () => {
  const engine = start();
  try {
    const w = engine.world;
    const value = <T>(r: { ok: true; value: T } | { ok: false; reason: string }) => {
      if (!r.ok) throw new Error(r.reason);
      return r.value;
    };
    value(w.resource(og.Wind)).speed = 0;
    engine.advance(12);
    const still = engine.hash();
    value(w.resource(og.WindState));
    expect(engine.hash()).toBe(still);
    Object.assign(value(w.resource(og.Wind)), { speed: 6, direction: { x: 0.6, y: 0, z: 0.8 } });
    engine.advance(1);
    const { x, z } = value(w.resource(og.WindState));
    expect(x).toBeCloseTo(0.06, 6);
    expect(z).toBeCloseTo(0.08, 6);
    engine.advance(30);
    expect(og.resetWorld(w, [SvRun]).ok).toBeTrue();
    engine.advance(1);
    expect(value(w.resource(og.WindState)).x).toBe(x);
    expect(value(w.resource(og.WindState)).z).toBe(z);
  } finally {
    engine.destroy();
  }
});

test("resetWorld releases only this run's assets and checkpoints, even if their users are gone", () => {
  const a = start(), b = start();
  const make = (world: World) => {
    const path = og.path.create(world, { points: [{ x: 0, y: 0, z: 0 }, { x: 1, y: 0, z: 0 }] });
    if (!path.ok) throw new Error(path.reason);
    return path.value;
  };
  try {
    const w = a.world;
    let owned!: ReturnType<typeof make>, other!: ReturnType<typeof make>;
    og.runAssets(b.world, world => { other = make(world); });
    expect(() => og.runAssets(w, world => {
      og.runAssets(world, nested => { owned = make(nested); });
      expect(og.path.destroy(world, make(world)).ok).toBeTrue();
      throw new Error("setup stopped");
    })).toThrow("setup stopped");
    const persistent = make(w);
    for (const world of [w, b.world]) expect(world.saveCheckpoint("retry", { resources: [SvRun] }).ok).toBeTrue();
    expect(og.resetWorld(w, [og.Time]).ok).toBeFalse();
    expect(w.restoreCheckpoint("retry").ok).toBeTrue();
    expect(og.path.length(w, owned).ok).toBeTrue();
    expect(og.resetWorld(w, []).ok).toBeTrue();
    expect(og.resetWorld(w, []).ok).toBeTrue();
    expect(w.restoreCheckpoint("retry").ok).toBeFalse();
    expect(og.path.length(w, owned).ok).toBeFalse();
    expect(og.path.length(w, persistent).ok).toBeTrue();
    expect(b.world.restoreCheckpoint("retry").ok).toBeTrue();
    expect(og.path.length(b.world, other).ok).toBeTrue();
  } finally {
    a.destroy();
    b.destroy();
  }
});

test("saveRecords reads the saved value without restoring and refuses missing records or bad text", () => {
  const engine = start();
  try {
    const w = engine.world;
    run(engine).marker = 7;
    const save = w.snapshot();
    if (!save.ok) throw new Error(save.reason);
    run(engine).marker = 23;
    expect(og.saveRecords(w, save.value, SvRun.name)).toMatchObject({ ok: true, value: [{ value: { marker: 7 } }] });
    expect(og.saveRecords(w, save.value, "Missing").ok).toBeFalse();
    expect(og.saveRecords(w, "not a save", SvRun.name).ok).toBeFalse();
    expect(run(engine).marker).toBe(23);
  } finally {
    engine.destroy();
  }
});

test("a save restored between ticks hashes as the saved world, and the world goes on as if it never left", () => {
  const engine = start();
  engine.advance(30);
  const save = engine.world.snapshot();
  if (!save.ok) throw new Error(save.reason);
  const hash = engine.hash();
  const coins = run(engine).coins;
  engine.advance(20);
  const extra = engine.world.spawn({ name: "extra" });
  expect(extra.ok).toBeTrue();
  expect(engine.hash()).not.toBe(hash);

  const restored = engine.world.restore(save.value);
  expect<unknown>(restored).toEqual({ ok: true });
  expect(engine.hash()).toBe(hash);
  expect(engine.world.tick).toBe(30);
  expect(run(engine).coins).toBe(coins);
  // The names came back with their entities; the one spawned since is gone.
  expect(engine.world.find("extra")).toBeNull();
  expect(x(engine, "sv-2")).toBeCloseTo(2 + 3 * 30 / 60, 4);

  // Ten more ticks from the save equal forty ticks of a world that never saved.
  engine.advance(10);
  const straight = start();
  straight.advance(40);
  expect(engine.hash()).toBe(straight.hash());
  // The save's size: three entities and a few resources.
  console.log(`save: ${save.value.length} characters for a world of ${engine.world.query().ok ? "3 entities" : "?"}`);
  engine.destroy();
  straight.destroy();
});

test("live names are unique, release the old name and survive deferred renames and restore", () => {
  const rename = defineSystem("SvRename", {}, (_q, time, world) => {
    if (time.tick !== 0) return;
    const entity = world.find("renamed")!;
    const result = world.setName(entity, "after-system");
    if (!result.ok) throw new Error(result.reason);
    expect(world.find("renamed")).toBeNull();
    expect(world.find("after-system")).toBe(entity);
    expect(world.nameOf(entity)).toBe("after-system");
    expect(world.spawn({ name: "bad name", bare: true }).ok).toBeFalse();
  });
  const token = og.game({ systems: [rename], start(world) {
    world.spawn({ name: "first" });
    world.spawn({ name: "occupied" });
  } });
  const created = createEngine(token as unknown as GameToken);
  if (!created.ok) throw new Error(created.reason);
  const engine = created.value;
  try {
    const world = engine.world;
    const first = world.find("first")!;
    expect(world.setName(first, "renamed").ok).toBeTrue();
    expect(world.find("first")).toBeNull();
    expect(world.nameOf(first)).toBe("renamed");
    expect(world.setName(first, "renamed").ok).toBeTrue();
    expect(world.setName(first, "occupied").ok).toBeFalse();
    for (const name of ["", "bad name", "#probe", "a:b", "a;b", "a=b", "界".repeat(86)]) {
      expect(world.setName(first, name).ok).toBeFalse();
    }
    expect(world.setName(first, "界".repeat(85) + "a").ok).toBeTrue();
    expect(world.setName(first, "renamed").ok).toBeTrue();
    expect(world.find("renamed")).toBe(first);
    expect(world.spawn({ name: "first" }).ok).toBeTrue();
    expect(engine.advance(1).ok).toBeTrue();
    expect(world.find("after-system")).toBe(first);
    const save = world.snapshot();
    if (!save.ok) throw new Error(save.reason);
    const hash = engine.hash();
    expect(world.setName(first, "changed-after-save").ok).toBeTrue();
    expect(engine.hash()).not.toBe(hash);
    expect(world.restore(save.value).ok).toBeTrue();
    expect(engine.hash()).toBe(hash);
    expect(world.find("after-system")).toBe(first);
    expect(world.find("changed-after-save")).toBeNull();
    expect(world.despawn(first).ok).toBeTrue();
    expect(world.setName(first, "dead").ok).toBeFalse();
  } finally {
    engine.destroy();
  }
});

type Round = { host: string; save: string; hash: string; next: string[]; restored?: { ok: boolean; hash: string; tick: number } };

function round(host: string, ...args: string[]): Round {
  const r = Bun.spawnSync(["bun", "tests/support/save-round.ts", "--host", host, ...args], { cwd: pkg });
  const out = new TextDecoder().decode(r.stdout);
  if (r.exitCode !== 0) throw new Error(`${host}: ${new TextDecoder().decode(r.stderr)}${out}`);
  return JSON.parse(out.trim().split("\n").pop()!) as Round;
}

test.skipIf(STALE_WASM)("one world saves to the same text on both hosts, publish included, and continues identically after a cross-host restore", () => {
  const node = round("node");
  const web = round("web");
  expect(web.save).toBe(node.save);
  if (!NO_PUBLISH_WASM) expect(round("publish").save).toBe(node.save);
  expect(web.hash).toBe(node.hash);
  const dir = mkdtempSync(join(tmpdir(), "og-save-"));
  const pairs: Array<[Round, string]> = [[node, "web"], [web, "node"]];
  if (!NO_PUBLISH_WASM) pairs.push([node, "publish"]);
  for (const [from, to] of pairs) {
    const file = join(dir, `${from.host}.txt`);
    writeFileSync(file, from.save);
    const back = round(to, "--restore", file);
    expect(back.restored?.ok).toBeTrue();
    expect(back.restored?.tick).toBe(30);
    // The publish build has no world dump to hash.
    if (to !== "publish") {
      expect(back.restored?.hash).toBe(from.hash);
      expect(back.next).toEqual(from.next);
    }
  }
});

test("named checkpoints stay local to a session, survive restores and replace only on success", () => {
  const a = start();
  const b = start();
  try {
    const w = a.world;
    const before = w.snapshot();
    expect(w.saveCheckpoint("").ok).toBeFalse();
    expect(w.saveCheckpoint("start").ok).toBeTrue();
    expect(w.snapshot()).toEqual(before);
    expect(b.world.restoreCheckpoint("start").ok).toBeFalse();
    run(a).marker = 17;
    expect(w.saveCheckpoint("retry", { resources: [SvRun] }).ok).toBeTrue();
    run(a).marker = 31;
    expect(w.saveCheckpoint("retry", { resources: [SvRun] }).ok).toBeTrue();
    const missing = defineResource("UnregisteredSaveTarget", { value: u32() });
    expect(w.saveCheckpoint("retry", { resources: [missing] }).ok).toBeFalse();
    for (let i = 0; i < 2; i++) {
      expect(w.restoreCheckpoint("start").ok).toBeTrue();
      expect(run(a).marker).toBe(0);
      expect(w.spawn({ name: "outside" }).ok).toBeTrue();
      expect(w.restoreCheckpoint("retry").ok).toBeTrue();
      expect(run(a).marker).toBe(31);
      expect(w.find("outside")).not.toBeNull();
    }
  } finally {
    a.destroy();
    b.destroy();
  }
});

test("session UI scope survives world.restore and stays out of world.snapshot", () => {
  const Counter = defineResource("SessionScopeCounter", { value: u32(0) });
  let saved = "";
  let afterFirst = "";
  let afterSecond = "";
  const g = og.game({
    resources: [Counter],
    start(world: World) {
      const saves = og.ui.scope(world, "saves", { session: true });
      const slot = saves.writable("start", "");
      const normal = og.ui.scope(world, "sim").writable("note", "initial");
      const snap = world.snapshot();
      if (!snap.ok) throw new Error(snap.reason);
      saved = snap.value;
      expect(slot.set(snap.value).ok).toBeTrue();
      expect(normal.set("changed").ok).toBeTrue();
      const c = world.resource(Counter);
      if (c.ok) c.value.value = 42;
      // Restoring from the snapshot stored in the session scope must leave the
      // session scope intact while rolling back normal scopes and resources.
      expect(world.restore(saves.get(slot)).ok).toBeTrue();
      afterFirst = saves.get(slot);
      expect(og.ui.scope(world, "sim").get(normal)).toBe("initial");
      const cAfter = world.resource(Counter);
      expect(cAfter.ok && cAfter.value.value).toBe(0);
      // A second restore proves the session scope was not cleared by the first.
      if (cAfter.ok) cAfter.value.value = 99;
      expect(world.restore(saves.get(slot)).ok).toBeTrue();
      afterSecond = saves.get(slot);
      expect(world.resource(Counter)).toEqual({ ok: true, value: expect.objectContaining({ value: 0 }) });
    },
  });
  const r = createEngine(g as unknown as GameToken);
  if (!r.ok) throw new Error(r.reason);
  const engine = r.value;
  try {
    expect(saved.length).toBeGreaterThan(0);
    expect(afterFirst).toBe(saved);
    expect(afterSecond).toBe(saved);
  } finally {
    engine.destroy();
  }
});
