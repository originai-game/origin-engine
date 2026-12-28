// The development inspector on a paused game. Its panel is the game's own UI,
// which only a tick lays out and hands input: a paused game must still show
// the panel and do what its controls ask.
import { afterAll, beforeAll, expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { bundleGame } from "../src/node/build.ts";
import { loadGame } from "../src/node/index.ts";
import type { Engine, Result } from "../src/runtime.ts";

const GAME = `import { og } from "@origingame/engine";
const must = (r) => { if (!r.ok) throw new Error(r.reason); return r.value; };
export default og.game({
  tick: 60, seed: 1,
  start(world) {
    must(world.spawn({ name: "marker", position: { x: 9, y: 0, z: -5 } }));
    const box = must(world.spawn({ name: "box", position: { x: 0, y: 0, z: -5 } }));
    const geometry = must(og.render.boxGeometry(world, { width: 2, height: 2, depth: 2 }));
    must(world.insert(box, og.Mesh, { geometry, material: must(og.render.standardMaterial(world, {})) }));
  },
});
`;

interface Element { name: string; x: number; y: number; width: number; height: number }

const dir = mkdtempSync(join(tmpdir(), "og-inspector-"));
let engine: Engine;

function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}
const frames = (n: number) => {
  for (let i = 0; i < n; i++) must(engine.frame(1000 / 60) as unknown as Result<unknown>);
};
const inspector = () => (engine.probe.dump({ what: "inspector" }) as unknown as { data: { open: boolean; selected: string | null } }).data;
const element = (name: string) => (engine.probe.dump({ what: "ui" }) as unknown as { elements: Element[] }).elements.find((e) => e.name === name);

function press(x: number, y: number) {
  for (const action of ["move", "down", "up"] as const) {
    expect(engine.probe.input({ kind: "pointer", action, x, y, button: "left" })).toBeTruthy();
    frames(1);
  }
  frames(3);
}
function click(name: string) {
  const e = element(name);
  if (!e) throw new Error(`the panel shows no ${name}`);
  press(e.x + e.width / 2, e.y + e.height / 2);
}

beforeAll(async () => {
  writeFileSync(join(dir, "main.ts"), GAME);
  const built = await bundleGame(join(dir, "main.ts"), join(dir, "game.mjs"));
  if (!built.ok) throw new Error(built.reason);
  engine = must(await loadGame(join(dir, "game.mjs")));
});
afterAll(() => {
  engine?.destroy();
  rmSync(dir, { recursive: true, force: true });
});

test("a paused game's inspector opens, steps, picks, edits, resumes and closes", () => {
  frames(5);
  engine.probe.pause();
  frames(2);
  const tick = engine.probe.tick();
  engine.probe.commands("inspect:on");
  frames(6);
  expect(element("Step")).toBeDefined();
  expect(engine.probe.tick()).toBe(tick);

  click("Step");
  expect(engine.probe.tick()).toBe(tick + 1);

  // The click after Pick is on the game, left of the panel, where the box is drawn.
  click("Pick");
  press(640, 360);
  expect(inspector().selected).toBe("box");

  click("castShadow");
  expect(engine.probe.get("box.og.Mesh.castShadow")).toMatchObject({ ok: true, value: false });

  click("position (m) x");
  for (const event of [
    { kind: "key", key: "KeyA", action: "down", modifiers: { control: true } },
    { kind: "text", text: "3" },
    { kind: "key", key: "Enter", action: "down" },
  ]) {
    expect(engine.probe.input(event as never)).toBeTruthy();
    frames(2);
  }
  expect(engine.probe.get("box.og.Transform.position")).toMatchObject({ ok: true, value: [3, 0, -5] });
  expect(engine.probe.tick()).toBe(tick + 1);

  click("Play");
  expect(engine.probe.tick()).toBeGreaterThan(tick + 1);
  engine.probe.pause();
  frames(2);
  click("Close");
  expect(inspector().open).toBe(false);
  expect(element("Step")).toBeUndefined();
});

test("a code edit's bundle runs on the page's engine, bringing none of its own", async () => {
  const out = join(dir, "code.mjs");
  const built = await bundleGame(join(dir, "main.ts"), out, "web-code");
  if (!built.ok) throw new Error(built.reason);
  const page = globalThis as { __og_engine__?: Record<string, unknown> };
  page.__og_engine__ = { "@origingame/engine": await import("@origingame/engine"), "@origingame/engine/ui/hot": await import("@origingame/engine/ui/hot") };
  try { expect((await import(out)).default).toBeDefined(); }
  finally { delete page.__og_engine__; }
  const sources = (JSON.parse(readFileSync(`${out}.map`, "utf8")) as { sources: string[] }).sources;
  expect(sources.filter((s) => s.includes("engine/src/ui/"))).toEqual([]);
});
