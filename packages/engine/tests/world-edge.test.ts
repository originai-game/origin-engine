// og.EdgeRule against og.WorldBounds, through the engine a game runs.
//
// Ways it could fail, and the test that catches each:
// - a body as fast as 100 m a tick, one under a moving parent or a walker gets out, or the
//   walker loses its ground at the edge and cannot jump → "everything is where …"
// - the default check fails what its rule lets out, or passes what has none → "the check …"
// - something the rule counts is not in a save → "a save taken …"
// - or is not taken back by a rollback → "two peers …"
// - a published game, which has no default checks, has no rules either → "a published …"
import { expect, test } from "bun:test";
import { og } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { must, start } from "./support/tile-walk.ts";
import { session } from "./support/session.ts";
import { webBuildReason } from "./support/web-build.ts";
import { edgeGame } from "./support/edge-game.ts";

declare const Bun: any;
const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");
const NO_PUBLISH_WASM = (await webBuildReason("web-publish")) !== null;

const violations = (e: ReturnType<typeof start>) => (e.probe.assertions() as unknown as { violations: { message: string }[] }).violations.map(v => v.message);

test("everything is where its rule lets it be after every tick", () => {
  const e = start("scripted", edgeGame(true));
  try {
    const world = e.world as unknown as World;
    const at = (name: string) => must(og.transform.localToWorld(world, world.find(name)!, { x: 0, y: 0, z: 0 }));
    let jumped = 0; const met = { shot: 0, ball: 0, arm: 0, walker: 0 };
    for (let t = 0; t < 600; t++) {
      must(e.advance(1));
      for (const [name, radius] of [["shot", 0.5], ["ball", 0.5], ["arm", 0.25], ["walker", 0.4], ["loop", 0]] as const) {
        const p = at(name), out = Math.sqrt(p.x * p.x + p.z * p.z);
        if (!(out <= 10 - radius + 1e-3)) throw new Error(`tick ${t}: ${name} is ${out} m out`);
        if (name !== "loop" && must(world.get(world.find(name)!, og.EdgeRule)).place === "out") met[name]++;
      }
      const w = world.find("walker")!, c = must(world.get(w, og.CharacterController));
      if (must(world.get(w, og.EdgeRule)).place === "out" && c.velocity.y > 3) jumped++;
      expect(at("walker").y).toBeGreaterThan(0.8);
    }
    for (const [k, n] of [...Object.entries(met), ["jumps", jumped] as const]) expect([k, n > 0]).toEqual([k, true]);
    const facts = e.probe.state().facts as Record<string, number>;
    for (const k of ["wrapped", "back", "gone", "held"]) expect([k, facts[k]! > 2]).toEqual([k, true]);
    expect(violations(e)).toEqual([]);
  } finally { e.destroy(); }
});

test("the check fails what left without a rule", () => {
  const e = start("scripted", og.game({ tick: 60, seed: 1, systems: [], start: world => {
    Object.assign(must(world.resource(og.WorldBounds)), { shape: "ellipse", min: { x: -10, y: -10, z: -10 }, max: { x: 10, y: 10, z: 10 } });
    // In the box from min to max, and outside the ellipse in it.
    must(world.spawn({ name: "bare", position: { x: 9, y: 0, z: 9 } }));
    must(world.insert(must(world.spawn({ name: "told", position: { x: 9, y: 0, z: -9 } })), og.EdgeRule, { action: "tell" }));
  } }));
  try {
    must(e.advance(2));
    expect(violations(e)).toEqual(["the entity left og.WorldBounds"]);
  } finally { e.destroy(); }
});

test("a save taken at any point goes on as the run did", () => {
  const e = start("scripted", edgeGame(true));
  try {
    const world = e.world as unknown as World, saves: string[] = [];
    // Every 7th tick: some fall while something waits out its time outside.
    for (let t = 0; t < 40; t++) { must(e.advance(7)); saves.push(must(world.snapshot())); }
    const end = og.net.hash(world);
    let waiting = 0;
    for (const [i, save] of saves.entries()) {
      if (i % 4 && i < 36) continue;
      must(world.restore(save));
      if (must(world.get(world.find("lost")!, og.EdgeRule)).outFor > 0) waiting++;
      if (i < 39) must(e.advance((39 - i) * 7));
      expect(og.net.hash(world)).toBe(end);
    }
    expect(waiting).toBeGreaterThan(0);
  } finally { e.destroy(); }
});

test("two peers that roll back at the edge confirm one world", async () => {
  const rolled = await session("./edge-game.ts", ["--rollback", "8"], ["--latency", "60", "--jitter", "20", "--loss", "3", "--seed", "7"]);
  expect(rolled[0].confirmedHash).not.toBeNull();
  expect(rolled[1].confirmedHash).toBe(rolled[0].confirmedHash);
  for (const p of rolled) {
    expect(p.status.desync).toBeNull();
    expect(p.facts.orders).toBe(50);
    expect(Math.min(p.facts.wrapped, p.facts.back, p.facts.gone, p.facts.held)).toBeGreaterThan(0);
  }
  expect(Math.max(...rolled.map((p: any) => p.status.rollbacks))).toBeGreaterThan(0);
}, 300_000);

test.skipIf(NO_PUBLISH_WASM)("a published game keeps the same rules", () => {
  const [node, publish] = ["node", "publish"].map(host => {
    const run = Bun.spawnSync(["bun", "tests/support/edge-round.ts", "--host", host], { cwd: pkg }), out = new TextDecoder().decode(run.stdout);
    if (run.exitCode !== 0) throw new Error(`${host}: ${new TextDecoder().decode(run.stderr)}${out}`);
    return JSON.parse(out.trim().split("\n").pop()!);
  });
  expect(publish.out).toEqual([]);
  for (const k of ["held", "wrapped", "back"]) expect([k, publish.tally[k] > 2]).toEqual([k, true]);
  expect(publish.tally).toEqual(node.tally);
  expect(publish.save === node.save).toBeTrue();
}, 120_000);
