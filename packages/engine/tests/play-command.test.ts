// `og play`: the game stays open between calls and its clock stands, so what was played by
// several calls is what one script plays, and what `--save` writes plays it again.
import { expect, test } from "bun:test";
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { ogBin } from "./support/og-bin.ts";

declare const Bun: {
  serve(options: { port: number; hostname: string; fetch: () => Response }): { port: number; stop(now: boolean): void };
  spawnSync(cmd: string[], options: { cwd: string; env: Record<string, string | undefined> }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
};

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");
const repo = join(pkg, "..", "..");
const game = join(repo, "target", "evidence", "play-command", "game");

const run = (cmd: string[]) => {
  const r = Bun.spawnSync(cmd, { cwd: repo, env: { ...process.env, OG_BIN: ogBin(), OG_ENGINE_PACKAGE: pkg, OG_RENDERER: "none" } });
  const text = (b: Uint8Array) => new TextDecoder().decode(b);
  return { code: r.exitCode, stdout: text(r.stdout), out: text(r.stdout) + text(r.stderr) };
};

const MAIN = `import { defineSystem, og } from "@origingame/engine";
const Walk = defineSystem("Walk", { reads: [og.Input], writes: [og.Transform] }, (_q, time, world) => {
  const hero = world.find("hero")!, t = world.get(hero, og.Transform);
  if (t.ok) world.set(hero, og.Transform, { position: { x: t.value.position.x + og.input.actionValue(world, "walk") * 3 * time.dt, y: 0, z: 0 } });
});
export default og.game({
  systems: [Walk],
  play: {
    past: (world, _ticks, [x]) => {
      const t = world.get(world.find("hero")!, og.Transform);
      return t.ok && t.value.position.x > Number(x) ? { done: true } : { actions: { walk: 0.7 } };
    },
  },
  start: (world) => {
    og.input.defineAction(world, { name: "walk", kind: "axis", bindings: [{ negative: "KeyA", positive: "KeyD" }, { control: "pad.leftX" }] });
    world.spawn({ name: "hero" });
  },
});
`;

// It breaks its rule once the hero is past 0.1 with KeyA and KeyD both down.
const BROKEN = MAIN.replace("  if (t.ok) world.set", `  const both = ["left", "right"].every((name) => og.input.actionValue(world, name) > 0);
  og.assert.always(!(t.ok && t.value.position.x > 0.1 && both), "never both ways");
  if (t.ok) world.set`).replace("    world.spawn", `    og.input.defineAction(world, { name: "left", kind: "button", bindings: [{ control: "KeyA" }] });
    og.input.defineAction(world, { name: "right", kind: "button", bindings: [{ control: "KeyD" }] });
    world.spawn`);

const freePort = () => {
  const probe = Bun.serve({ port: 0, hostname: "127.0.0.1", fetch: () => new Response("") });
  const { port } = probe;
  probe.stop(true);
  return port;
};

test("calls play as one script, and what is saved plays it again", () => {
  rmSync(dirname(game), { recursive: true, force: true });
  const created = run(["bun", join(repo, "packages/create/bin/create.ts"), game, "--name", "Played"]);
  expect(created.code, created.out).toBe(0);
  writeFileSync(join(game, "src/main.ts"), MAIN);
  const port = String(freePort());
  const play = (...args: string[]) => {
    const r = run([ogBin(), "play", ...args, "--project", game, "--port", port, "--no-check", "--json"]);
    return { ...r, answer: JSON.parse(r.stdout.trim().split("\n").at(-1)!) };
  };
  try {
    const first = play("play:past:1;wait:0.02");
    expect(first.code, first.out).toBe(0);
    expect(first.answer.steps.map((s: { ok: boolean }) => s.ok)).toEqual([true, true]);

    // The clock stood meanwhile. A step that fails drops the rest and moves nothing.
    const failed = play("play:nowhere;play:past:9");
    expect(failed.code).toBe(1);
    expect(failed.answer.tick).toBe(first.answer.tick);
    expect(failed.answer.notPlayed).toEqual(["play:past:9"]);

    // `get` reads down to one number, and names what an entity has when it lacks what was asked.
    const read = play("get:hero.og.Transform.position.x;get:hero.Transform.position");
    expect(JSON.parse(readFileSync(read.answer.steps[0].files[0], "utf8")).value).toBeGreaterThan(1);
    expect(read.answer.steps[1].reason).toContain("it has og.Transform");

    const saved = join(game, "tests/walked.og.ts");
    const last = play("key_down:KeyA;wait:0.31;key_up:KeyA;dump_world:end.json", "--save", saved);
    const input = play("", "--save", join(game, "takes/walked.input.json"));
    expect(input.code, input.out).toBe(0);
    expect(last.code, last.out).toBe(0);
    const world = JSON.parse(readFileSync(last.answer.steps.at(-1).files[0], "utf8"));

    const test = run([ogBin(), "test", game, "--filter", "walked.og.ts", "--json", "--no-check"]);
    const result = test.stdout.trim().split("\n").map((l) => JSON.parse(l)).find((e) => e.event === "playtest");
    expect(result?.ok, test.out).toBe(true);
    expect(result.hash).toBe(world.hash);

    // The input itself plays from the first tick only, and is the same run: `play:past` as the
    // actions it held, not the way it would find now.
    expect(play("replay:takes/walked.input.json").answer.steps[0].reason).toContain("og play quit");
    play("quit");
    writeFileSync(join(game, "src/main.ts"), MAIN.replace("> Number(x) ?", "> 0 ?"));
    const again = play("on:entity:hero:og.Transform.position.x>0.5=>get:og.Time;replay:takes/walked.input.json;dump_world:again.json");
    expect(again.code, again.out).toBe(0);
    expect(JSON.parse(readFileSync(again.answer.steps.at(-1).files[0], "utf8")).hash).toBe(world.hash);
    // It gives what the recording holds and no more: what it once wrote is not written over.
    const take = (name: string) => readFileSync(join(game, "takes", name), "utf8");
    play("", "--save", join(game, "takes/again.input.json"));
    expect(take("again.input.json")).toBe(take("walked.input.json"));
    expect(take("walked.input.json")).not.toContain("end.json");
  } finally {
    const closed = play("quit");
    expect(closed.answer.open, closed.out).toBe(false);
  }
}, 180_000);

test("what og explore finds, og play shows", () => {
  const found = join(dirname(game), "found");
  rmSync(found, { recursive: true, force: true });
  const created = run(["bun", join(repo, "packages/create/bin/create.ts"), found, "--name", "Found"]);
  expect(created.code, created.out).toBe(0);
  writeFileSync(join(found, "src/main.ts"), BROKEN);
  const search = run([ogBin(), "explore", found, "--first", "--seconds", "60", "--web", "off", "--no-check", "--json"]);
  expect(search.code, search.out).toBe(0);
  const [finding] = JSON.parse(search.stdout.trim().split("\n").at(-1)!).findings;
  expect(finding?.site.name, search.out).toBe("never both ways");

  const port = String(freePort());
  const shown = run([ogBin(), "play", `replay:${finding.repro.file};dump_world:shown.json;quit`, "--project", found, "--port", port, "--no-check", "--json"]);
  expect(shown.code, shown.out).toBe(0);
  const { steps, violations } = JSON.parse(shown.stdout.trim().split("\n").at(-1)!);
  expect(JSON.parse(readFileSync(steps.at(-1).files[0], "utf8")).hash).toBe(finding.repro.hash);
  expect(violations).toHaveLength(1);
  expect(violations[0]).toStartWith(`tick ${finding.tick}: never both ways`);
}, 180_000);
