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
// - a road between tiles is short a length, or its edges do not meet; or a
//   bridge is missing from a tile it crosses, or a tile finer than the macro
//   map stands over its road → "roads and bridges …"
// - the ground a bridge's ends lie on keeps its grass, which comes up through
//   the deck, or the ground under its span loses it → "a road paints …"
// - a long stone bridge is not cut at its piers, or a body does not get onto,
//   along or off it, or through its parapet → "a character crosses …"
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
    // The first tick's are there in it, whatever the budget.
    const first = must(ask([], 2, 1, 1));
    expect([first.loaded.map(t => [t.x, t.z]), first.pending]).toEqual([[[2, 1], [2, 0], [1, 1], [1, 0]], 0]);
    e.advance(1);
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

test("roads and bridges stand whole over the tiles they cross", () => {
  // Hills with a strait across the middle, beside a tile's edge; the roads
  // run over the world's zero, one joining another.
  const size = { x: 480, y: 360 }, columns = 97, rows = 73, side = 120;
  const heights = Float32Array.from({ length: columns * rows }, (_, i) => {
    const x = (i % columns) * 5 - 240, z = Math.floor(i / columns) * 5 - 180;
    return 6 + 4 * Math.sin(x / 40) * Math.cos(z / 33) - 14 * Math.exp(-(((x - 8) / 9) ** 2));
  });
  const world = { columns, rows, size, sea: -1, stages: [{ kind: "roads", points: [{ x: -210, y: -20 }, { x: 210, y: 10 }, { x: -100, y: 150 }, { x: 150, y: -150 }], cost: { grade: 0.12, bridge: 60 }, camber: 0.5,
    section: { parts: [{ name: "deck", width: 2.5, top: { x: 0.1, y: 0 } }, { name: "verge", width: 1.5, on: "ground" }] } }], detail: { tilesX: 4, tilesZ: 3, firstX: -2, firstZ: -1, samples: 61 } };
  type Stretch = ReturnType<typeof tile>["roads"][number];
  const tile = (x: number, z: number, halo = 0) => must(og.procgen.terrainTile(world as never, x, z, heights, undefined, halo));
  const stands = new Map<string, { at: string[]; made: Stretch }>();
  let lengths: number[] = [];
  for (let z = -1; z < 2; z++) for (let x = -2; x < 2; x++) {
    const t = tile(x, z);
    lengths = t.settlement.roads.map(r => r.distances[r.distances.length - 1]!);
    for (const s of t.roads) {
      const key = `${s.road} ${s.from}`, known = stands.get(key);
      if (known) expect(s).toEqual(known.made);
      stands.set(key, { at: [...known?.at ?? [], `${x},${z}`], made: s });
    }
  }
  const all = [...stands.values()];
  for (const { at, made } of all) expect(made.tiles.map(t => `${t.x},${t.z}`).sort()).toEqual(at.sort());
  expect(all.some(s => s.made.bridge && s.at.length > 1)).toBeTrue();
  expect(all.filter(s => !s.made.bridge).every(s => s.at.length === 1 && s.made.to - s.made.from <= side + 0.01)).toBeTrue();
  // A stretch's corners at a distance along the road, in the world.
  const edge = ({ position: o, parts }: Stretch, name: string, d: number) => {
    const { positions: p, normals: n, uvs } = parts.find(q => q.name === name)!.mesh, out = new Set<string>();
    for (let i = 0; i < uvs.length / 2; i++) if (Math.abs(uvs[i * 2 + 1]! - d) < 1e-3)
      out.add([p[i * 3]! + o.x, p[i * 3 + 1]!, p[i * 3 + 2]! + o.z, n[i * 3]!, n[i * 3 + 1]!, n[i * 3 + 2]!, uvs[i * 2]!].map(v => v.toFixed(3)).join());
    return [...out].sort();
  };
  let met = 0;
  lengths.forEach((length, road) => {
    const run = all.map(s => s.made).filter(s => s.road === road).sort((a, b) => a.from - b.from);
    expect([run[0]!.from, run[run.length - 1]!.to]).toEqual([0, length]);
    for (let k = 1; k < run.length; k++) {
      const [a, b] = [run[k - 1]!, run[k]!];
      expect(b.from).toBe(a.to);
      if (a.bridge || b.bridge) continue;
      for (const name of ["deck", "verge"]) if (a.parts.some(p => p.name === name) && b.parts.some(p => p.name === name)) {
        expect(edge(b, name, a.to)).toEqual(edge(a, name, a.to));
        met += edge(a, name, a.to).length;
      }
    }
  });
  expect(met).toBeGreaterThan(0);
  // The ground its edges were laid on is made beside the tile, not answered.
  const [bare, wide] = [tile(-1, 0), tile(-1, 0, 5)], across = 61 + 10;
  for (let r = 0; r < 61; r++) expect(bare.heights.subarray(r * 61, (r + 1) * 61)).toEqual(wide.heights.slice((r + 5) * across + 5, (r + 5) * across + 66));
  expect(bare.roads).toEqual(wide.roads);
  // Tiles finer than the macro map: their ground still lies under the roads.
  let over = -Infinity;
  for (let z = -1; z < 2; z++) for (let x = -2; x < 2; x++) {
    const t = tile(x, z, 8), ground = (px: number, pz: number) => {
      const u = px / 2 - x * 60 + 8, v = pz / 2 - z * 60 + 8, c = Math.floor(u), r = Math.floor(v), at = (i: number, j: number) => t.heights[(r + j) * 77 + c + i]!;
      return (at(0, 0) * (c + 1 - u) + at(1, 0) * (u - c)) * (r + 1 - v) + (at(0, 1) * (c + 1 - u) + at(1, 1) * (u - c)) * (v - r);
    };
    for (const { position: o, parts, bridge } of t.roads) for (const { positions: p, normals: n } of bridge ? [] : parts.map(q => q.mesh))
      for (let i = 0; i < p.length; i += 3) if (n[i + 1]! > 0.5) over = Math.max(over, ground(p[i]! + o.x, p[i + 2]! + o.z) - p[i + 1]!);
  }
  expect(over).toBeLessThan(0.05);
});

test("a road paints the ground up to where its bridge leaves it, and none under the span", () => {
  // Level ground cut by a gorge 6 m deep: the bridge's ends lie on the banks.
  const columns = 97, samples = 193, size = { x: 96, y: 96 };
  const macro = Float32Array.from({ length: columns * columns }, (_, i) => 3 - 6 * Math.exp(-((((i % columns) - 48) / 6.5) ** 4)));
  const tile = must(og.procgen.terrainTile({ columns, rows: columns, size, sea: -0.6, detail: { tilesX: 1, tilesZ: 1, firstX: 0, firstZ: 0, samples },
    stages: [{ kind: "roads", points: [{ x: -44, y: 6 }, { x: 40, y: -1 }], cost: { grade: 0.12, bridge: 40, bridgeCost: 2 }, section: { parts: [{ width: 1.5, layer: 1 }] } }] }, 0, 0, macro));
  const [road] = tile.settlement.roads, [bridge] = road!.bridges;
  let ends = 0, span = 0;
  for (const [i, p] of road!.stations.entries()) {
    if (road!.distances[i]! < bridge!.x || road!.distances[i]! > bridge!.y) continue;
    const at = Math.round(p.z * 2) * samples + Math.round(p.x * 2), over = p.y - tile.heights[at]!;
    if (over < 0.3) { ends++; expect(tile.control![4 * at + 1]).toBeGreaterThan(127); }
    if (over > 1) { span++; expect(tile.control![4 * at + 1]).toBeLessThan(127); }
  }
  expect(Math.min(ends, span)).toBeGreaterThan(1);
});

test("a character crosses a stone bridge cut between tiles, and stops at its parapet", () => {
  // A strait wider than a tile, one road over it.
  const size = { x: 240, y: 120 }, columns = 49, rows = 25, side = 60;
  const heights = Float32Array.from({ length: columns * rows }, (_, i) => {
    const x = (i % columns) * 5 - 120, z = Math.floor(i / columns) * 5 - 60;
    return 5 + 2 * Math.sin(x / 30) * Math.cos(z / 25) - 12 * Math.exp(-((x / 40) ** 4));
  });
  const world = { columns, rows, size, sea: -1, stages: [{ kind: "roads", points: [{ x: -110, y: -20 }, { x: 110, y: 15 }], cost: { grade: 0.12, bridge: 120 }, camber: 1.5, stoneBridge: { masonry: { course: 0.5, length: 1, relief: 0 } },
    section: { parts: [{ name: "deck", width: 2, top: { x: 0.1, y: 0 } }] } }], detail: { tilesX: 4, tilesZ: 2, firstX: -2, firstZ: -1, samples: 31 } };
  const e = start("scripted", og.game({ tick: 60, seed: 1 }));
  try {
    const w = e.world as unknown as World, pieces = new Map<number, { to: number; bridge: boolean; tiles: number }>();
    let road: ReturnType<typeof tile>["settlement"]["roads"][number] | undefined;
    const tile = (x: number, z: number) => must(og.procgen.terrainTile(world as never, x, z, heights));
    for (let z = -1; z < 1; z++) for (let x = -2; x < 2; x++) {
      const t = tile(x, z), info = must(og.terrain.create(w, { size: { x: side, y: side }, columns: 31, rows: 31, heights: t.heights }));
      road = t.settlement.roads[0]!;
      must(w.insert(must(w.spawn({ position: { x: (x + 0.5) * side, y: 0, z: (z + 0.5) * side } })), og.Collider, { shape: "heightfield", mesh: info.geometry }));
      for (const s of t.roads) {
        if (pieces.has(s.from)) continue;
        pieces.set(s.from, { to: s.to, bridge: s.bridge, tiles: s.tiles.length });
        must(w.insert(must(w.spawn({ position: s.position })), og.Collider, { shape: "trimesh", mesh: must(og.render.bufferGeometry(w, s.collision)) }));
      }
    }
    const { stations, distances, bridges } = road!, [bridge] = bridges, laid = [...pieces.values()].filter(p => p.bridge);
    expect(bridge!.y - bridge!.x).toBeGreaterThan(side);
    expect(laid.length).toBeGreaterThan(1);
    expect(Math.max(...[...pieces].map(([from, p]) => p.to - from))).toBeLessThanOrEqual(side + 0.01);
    const at = (d: number) => {
      const i = Math.max(1, distances.findIndex(q => q >= d)), [a, b] = [stations[i - 1]!, stations[i]!], k = (d - distances[i - 1]!) / (distances[i]! - distances[i - 1]!);
      return { x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k, z: a.z + (b.z - a.z) * k };
    };
    const [from, to] = [bridge!.x - 10, bridge!.y + 10], hero = must(w.spawn({ position: { ...at(from), y: at(from).y + 1 } }));
    must(w.insert(hero, og.Collider, { shape: "capsule", radius: 0.3, height: 1 }));
    must(w.insert(hero, og.CharacterController, {}));
    e.advance(30);
    const where = () => must(w.get(hero, og.Transform)).position;
    // 4 m/s along the line: on the deck's own height all the way.
    for (let d = from; d < to; d += 4 / 60) {
      const p = where(), aim = at(d + 0.5), dx = aim.x - p.x, dz = aim.z - p.z, l = Math.hypot(dx, dz);
      must(w.set(hero, og.CharacterController, { move: { x: dx / l * 4, y: 0, z: dz / l * 4 } }));
      e.advance(1);
      const now = where(), line = at(d);
      expect(must(w.get(hero, og.CharacterController)).grounded).toBeTrue();
      expect(Math.hypot(now.x - line.x, now.z - line.z)).toBeLessThan(1);
      expect(Math.abs(now.y - 0.8 - line.y - 0.1)).toBeLessThan(0.06);
    }
    // Straight at the parapet from the middle: its face stands on the deck's edge.
    const mid = (bridge!.x + bridge!.y) / 2, [a, b] = [at(mid), at(mid + 1)], out = { x: -(b.z - a.z), z: b.x - a.x };
    must(w.set(hero, og.Transform, { position: { ...a, y: a.y + 1 } }));
    must(w.set(hero, og.CharacterController, { move: { x: out.x * 4, y: 0, z: out.z * 4 } }));
    e.advance(120);
    const p = where();
    expect((p.x - a.x) * out.x + (p.z - a.z) * out.z + 0.3).toBeCloseTo(2, 1);
  } finally { e.destroy(); }
}, 20_000); // about 4 s alone, over 5 s beside a build

test("two players apart are each given their ground, due as if alone", () => {
  // Their squares apart (columns -1 to 0 and 2), then meeting on column 0.
  const routes = [[-1, -1, -1, -1], [2, 2, 2, 1]] as const;
  const walk = (players: readonly (readonly number[])[]) => {
    const e = start("scripted", og.game({ tick: 60, seed: 1 }));
    try {
      const w = e.world as unknown as World, s = must(og.terrain.stream(w, desc));
      const at = new Map<string, number>(), live = new Map<string, TileAddress>();
      e.advance(1);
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
  // Half of the twelve tiles: the others are the first tick's, there in it.
  expect(due.loads.length).toBe(6);
  expect(due.loads.every(l => l.kind === "tile" && l.ok)).toBeTrue();
  // Every third tile seven ticks late, and one never.
  const late = due.loads.slice(0, -1).map(l => l.request % 3 ? l : { ...l, tick: l.tick + 7 });
  const held = run("scripted", late);
  expect(held.made).not.toEqual(due.made);
  expect(run("display", held.loads).made).toEqual(held.made);
  expect(run("scripted", [{ kind: "data", request: 0, tick: 3, ok: true }]).made).toEqual(due.made);
});
