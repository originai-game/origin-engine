// A tiled world's tiles asked for by the simulation and ready at a tick
// (og.terrain.stream, og.terrain.streamTiles).
//
// Ways it could fail, and the test that catches each:
// - the tiles about a point are not the square's, not nearest first, or not
//   og.procgen.terrainTile's; edges do not meet → "tiles come nearest first …"
// - a tile's address is not its place, or what was laid on it is answered from
//   elsewhere than the world's zero → "a tile's sites lie on it …"
// - a tile read from the disk, or kept in memory, is ready at another tick
//   than one just made, or a restored world asks or answers otherwise →
//   "what the disk holds changes no tick"
// - players apart drop each other's tiles, or start their wait again → "two
//   players apart …"
// - a restored world's tile that is due before its game opens the stream is a
//   tick late → "a save taken at any tick …"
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
    const ask = (resident: readonly TileAddress[], x: number, z: number, budget = 9) => og.terrain.streamTiles(w, s, resident, [{ x, z }], budget);
    expect(must(ask([], -1, -1))).toEqual({ loaded: [], released: [], pending: 4 });
    expect(og.loading.idle(w)).toBeFalse();
    e.advance(4);
    expect(must(ask([], -1, -1)).loaded).toEqual([]);
    e.advance(1);
    const two = must(ask([], -1, -1, 2));
    expect([two.loaded.map(t => [t.x, t.z]), two.pending]).toEqual([[[-1, -1], [0, -1]], 2]);
    const all = must(ask([], -1, -1));
    expect([all.loaded.map(t => [t.x, t.z]), all.pending]).toEqual([[[-1, -1], [0, -1], [-1, 0], [0, 0]], 0]);
    for (const t of all.loaded) expect(t.data).toEqual(must(og.procgen.terrainTile(terrain, t.x, t.z, undefined, undefined, 3)));
    const wide = 33 + 6, at = (t: ResidentTile, c: number, r: number) => t.data.heights[(r + 3) * wide + c + 3];
    for (let r = 0; r < 33; r++) expect(at(all.loaded[0]!, 32, r)).toBe(at(all.loaded[1]!, 0, r)!);
    expect(must(ask(all.loaded, -1, -1))).toEqual({ loaded: [], released: [], pending: 0 });
    const far = must(ask(all.loaded, 2, 1));
    expect([far.released.length, far.pending]).toEqual([4, 4]);
    for (const bad of [ask([], 3, 0), ask([], 0, 2), ask([], -2, 0), ask([], 0, 0, 0), ask([{ x: 0, z: 0 }, { x: 0, z: 0 }], 0, 0)]) expect(bad.ok).toBeFalse();
    expect(og.terrain.stream(w, { ...desc, terrain: { columns: 17, rows: 17 } }).ok).toBeFalse();
  } finally { e.destroy(); }
});

test("a tile's sites lie on it, in metres from the world's zero", () => {
  // The same world standing about its zero, and wholly on one side of it.
  const sites = (firstX: number, firstZ: number) => {
    const world = { ...terrain, size: { x: 960, y: 720 }, stages: [{ kind: "roads", sites: { count: 6, spacing: 120, least: 0.1, slope: { min: 0, max: 80, fade: 10 }, height: { min: -100, max: 100, fade: 0 }, water: { min: 0, max: 1e10, fade: 0 } }, section: { parts: [{ name: "deck", width: 4 }] } }],
      detail: { ...terrain.detail, firstX, firstZ } } as const;
    const all: { x: number; z: number }[] = [];
    for (let z = firstZ; z < firstZ + 3; z++) for (let x = firstX; x < firstX + 4; x++) {
      const { settlement } = must(og.procgen.terrainTile(world, x, z));
      for (const { position: at } of settlement.sites) {
        expect([Math.floor(at.x / 240), Math.floor(at.y / 240)]).toEqual([x, z]);
        all.push({ x: at.x - firstX * 240, z: at.y - firstZ * 240 });
      }
    }
    return all;
  };
  const about = sites(-2, -1);
  expect(about.length).toBeGreaterThan(2);
  const beside = sites(-9, 5);
  expect(beside.length).toBe(about.length);
  about.forEach((s, i) => { expect(beside[i]!.x).toBeCloseTo(s.x, 2); expect(beside[i]!.z).toBeCloseTo(s.z, 2); });
});

test("two players apart are each given their ground, due as if alone", () => {
  // Their squares apart (columns -1 to 0 and 2), then meeting on column 0.
  const routes = [[-1, -1, -1, -1], [2, 2, 2, 1]] as const;
  const walk = (players: readonly (readonly number[])[]) => {
    const e = start("scripted", og.game({ tick: 60, seed: 1 }));
    try {
      const w = e.world as unknown as World, s = must(og.terrain.stream(w, desc));
      const at = new Map<string, number>(), live = new Map<string, TileAddress>();
      for (let t = 0; t < 40; t++) {
        const centres = players.map(p => ({ x: p[Math.floor(t / 10)]!, z: -1 }));
        const got = must(og.terrain.streamTiles(w, s, [...live.values()], centres, 9));
        for (const { x, z } of got.released) live.delete(`${x},${z}`);
        for (const { x, z } of got.loaded) {
          expect(at.has(`${x},${z}`)).toBeFalse();
          at.set(`${x},${z}`, t); live.set(`${x},${z}`, { x, z });
        }
        e.advance(1);
      }
      return { at, live: [...live.keys()].sort() };
    } finally { e.destroy(); }
  };
  const both = walk(routes), alone = routes.map(r => walk([r]));
  for (const one of alone) for (const [tile, t] of one.at) expect(both.at.get(tile)!).toBeLessThanOrEqual(t);
  expect(both.live).toEqual([...new Set(alone.flatMap(o => o.live))].sort());
  expect(Math.max(...["-1,-1", "2,-1", "-1,0", "2,0"].map(k => both.at.get(k)!))).toBe(5);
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

test("a save taken at any tick goes on in a new engine as the world it was taken from", () => {
  const a = start("scripted");
  try {
    const saves: string[] = [], made: number[] = [];
    for (let t = 0; t < 30; t++) {
      made.push(...hashes(a, 1) as unknown as number[]);
      saves.push(must((a.world as unknown as World).snapshot()) as unknown as string);
    }
    made.push(...hashes(a, 10) as unknown as number[]);
    const apart = saves.flatMap((save, t) => {
      const b = start("scripted");
      try {
        must((b.world as unknown as World).restore(save as never) as never);
        const on = hashes(b, 10) as unknown as number[], at = on.findIndex((h, k) => h !== made[t + 1 + k]);
        return at < 0 ? [] : [`saved after tick ${t + 1}, apart ${at + 1} later`];
      } finally { b.destroy(); }
    });
    expect(apart).toEqual([]);
  } finally { a.destroy(); }
}, 60_000);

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
