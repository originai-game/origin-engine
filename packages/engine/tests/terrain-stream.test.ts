// A tiled world's tiles asked for by the simulation and ready at a tick
// (og.terrain.stream, og.terrain.streamTiles).
//
// Ways it could fail, and the test that catches each:
// - the tiles about a point are not the square's, not nearest first, or not
//   og.procgen.terrainTile's; edges do not meet → "tiles come nearest first …"
// - a tile read from the disk, or kept in memory, is ready at another tick
//   than one just made, or a restored world asks or answers otherwise →
//   "what the disk holds changes no tick"
// - a late tile's tick is not journaled, or a replay does not hold it to
//   it, or refuses a journal without tiles → "a replay makes a late tile …"
import { expect, test } from "bun:test";
import { og } from "@origingame/engine";
import type { ResidentTile, TileAddress, World } from "@origingame/engine";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { desc, hashes, must, start, terrain } from "./support/tile-walk.ts";

const here = dirname(fileURLToPath(import.meta.url));

test("tiles come nearest first, as terrainTile makes them, when they are due", () => {
  const e = start("scripted", og.game({ tick: 60, seed: 1 }));
  try {
    const w = e.world as unknown as World;
    const s = must(og.terrain.stream(w, desc));
    expect(must(og.terrain.stream(w, desc))).toBe(s);
    const ask = (resident: readonly TileAddress[], x: number, z: number, budget = 9) => og.terrain.streamTiles(w, s, resident, x, z, budget);
    expect(must(ask([], 0, 0))).toEqual({ loaded: [], released: [], pending: 4 });
    expect(og.loading.idle(w)).toBeFalse();
    e.advance(4);
    expect(must(ask([], 0, 0)).loaded).toEqual([]);
    e.advance(1);
    const two = must(ask([], 0, 0, 2));
    expect([two.loaded.map(t => [t.x, t.z]), two.pending]).toEqual([[[0, 0], [1, 0]], 2]);
    const all = must(ask([], 0, 0));
    expect([all.loaded.map(t => [t.x, t.z]), all.pending]).toEqual([[[0, 0], [1, 0], [0, 1], [1, 1]], 0]);
    for (const t of all.loaded) expect(t.data).toEqual(must(og.procgen.terrainTile(terrain, t.x, t.z, undefined, undefined, 3)));
    const wide = 33 + 6, at = (t: ResidentTile, c: number, r: number) => t.data.heights[(r + 3) * wide + c + 3];
    for (let r = 0; r < 33; r++) expect(at(all.loaded[0]!, 32, r)).toBe(at(all.loaded[1]!, 0, r)!);
    expect(must(ask(all.loaded, 0, 0))).toEqual({ loaded: [], released: [], pending: 0 });
    const far = must(ask(all.loaded, 3, 2));
    expect([far.released.length, far.pending]).toEqual([4, 4]);
    for (const bad of [ask([], 4, 1), ask([], 1, 3), ask([], 1, 1, 0), ask([{ x: 0, z: 0 }, { x: 0, z: 0 }], 0, 0)]) expect(bad.ok).toBeFalse();
    expect(og.terrain.stream(w, { ...desc, terrain: { columns: 17, rows: 17 } }).ok).toBeFalse();
  } finally { e.destroy(); }
});

test("what the disk holds changes no tick", () => {
  const dir = mkdtempSync(join(tmpdir(), "og-tiles-"));
  const run = () => {
    const child = spawnSync(process.execPath, [join(here, "support/tile-walk.ts"), "90"],
      { env: { ...process.env, OG_TERRAIN_CACHE: dir }, cwd: join(here, ".."), encoding: "utf8" });
    if (child.status !== 0) throw new Error(child.stderr);
    return JSON.parse(child.stdout) as string[];
  };
  try {
    const cold = run();
    expect(new Set(cold).size).toBe(90);
    expect(readdirSync(dir).length).toBeGreaterThan(0);
    expect(run()).toEqual(cold);
  } finally { rmSync(dir, { recursive: true, force: true }); }
}, 60_000);

test("a save taken while tiles are asked for goes on as the world it was taken from", () => {
  const a = start("scripted"), b = start("scripted");
  try {
    hashes(a, 14);
    const save = must((a.world as unknown as World).snapshot());
    const on = hashes(a, 40);
    must((b.world as unknown as World).restore(save) as never);
    expect(hashes(b, 40)).toEqual(on);
  } finally { a.destroy(); b.destroy(); }
});

test("a replay makes a late tile ready at the tick the journal holds", () => {
  const run = (kind: "display" | "scripted", loads?: ReturnType<typeof og.load.completions>) => {
    const e = start(kind);
    try {
      if (loads) must(og.load.replayCompletions(e.world as unknown as World, loads) as never);
      const made = hashes(e, 90);
      return { made, loads: [...og.load.completions(e.world as unknown as World)] };
    } finally { e.destroy(); }
  };
  const due = run("scripted");
  expect(due.loads.length).toBeGreaterThan(6);
  expect(due.loads.every(l => l.kind === "tile" && l.ok)).toBeTrue();
  // Every third tile seven ticks late, and one never.
  const late = due.loads.slice(0, -1).map(l => l.request % 3 ? l : { ...l, tick: l.tick + 7 });
  const held = run("scripted", late);
  expect(held.made).not.toEqual(due.made);
  expect(run("display", held.loads).made).toEqual(held.made);
  expect(run("scripted", [{ kind: "data", request: 0, tick: 3, ok: true }]).made).toEqual(due.made);
});
