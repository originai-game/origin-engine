import { beforeAll, expect, test } from "bun:test";
import { og } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";

beforeAll(() => { loadNativeHost(); });

const desc = { columns: 17, rows: 17, size: { x: 64, y: 48 }, noise: { minHeight: -5, maxHeight: 8 },
  detail: { tilesX: 4, tilesZ: 3, samples: 33 } };

test("stream prioritises the eye, clips its prefetch ring and returns exact heights after eviction", () => {
  const s = og.procgen.terrainStream(desc, 1, 65536);
  const a = s.query([], 0, 0, 1);
  expect(a.pending).toBe(3);
  expect(a.loaded.map(p => [p.x, p.z])).toEqual([[0, 0]]);
  const b = s.query(a.loaded, 0, 0, 3);
  expect(b.pending).toBe(0);
  const left = a.loaded[0].data.heights;
  const right = b.loaded[0].data.heights;
  for (let row = 0; row < 33; row++) expect(left[row * 33 + 32]).toBe(right[row * 33]);
  expect(() => s.query([], 4, 1, 1)).toThrow();
  expect(() => s.query([], 1, 1, 0)).toThrow();
  const mounted = [...a.loaded, ...b.loaded];
  const c = s.query(mounted, 3, 2, 2);
  expect(c.released.length).toBe(4);
  expect(s.query(c.loaded, 0, 0, 4).loaded).toEqual(mounted);
  expect(s.query([], 0, 0, 1)).toEqual(a);
  const restored = og.procgen.terrainStream(desc, 1, 0);
  expect(restored.query(mounted, 0, 0, 1)).toEqual({ loaded: [], released: [], pending: 0 });
  expect(restored.query(a.loaded, 0, 0, 3)).toEqual(b);
});

test("a one-tile cache cannot change subsequent requests", () => {
  const { noise, ...grid } = desc;
  const s = og.procgen.terrainStream(grid, 0, 33 * 33, new Float32Array(17 * 17));
  const a = s.query([], 0, 1, 1);
  expect(s.query([], 0, 1, 1)).toEqual(a);
  const b = s.query(a.loaded, 2, 1, 1);
  expect(s.query(b.loaded, 0, 1, 1).loaded).toEqual(a.loaded);
});

test("a halo is the neighbours' own samples, kept through the cache, around an unchanged tile", () => {
  const halo = 3, wide = 33 + 2 * halo;
  const plain = og.procgen.terrainStream(desc, 1, 65536).query([], 1, 1, 2).loaded;
  const s = og.procgen.terrainStream(desc, 1, 65536, null, null, halo);
  const [a, b] = s.query([], 1, 1, 2).loaded;
  expect([a.data.columns, a.data.rows, a.data.halo, a.data.heights.length]).toEqual([33, 33, halo, wide * wide]);
  expect([a.data.minHeight, a.data.maxHeight]).toEqual([plain[0].data.minHeight, plain[0].data.maxHeight]);
  const at = (t: typeof a, c: number, r: number) => t.data.heights[(r + halo) * wide + c + halo];
  const [dx, dz] = [(b.x - a.x) * 32, (b.z - a.z) * 32];
  let shared = 0;
  for (let r = -halo; r < 33 + halo; r++) for (let c = -halo; c < 33 + halo; c++) {
    if (c >= 0 && c < 33 && r >= 0 && r < 33) expect(at(a, c, r)).toBe(plain[0].data.heights[r * 33 + c]);
    if (Math.abs(c - dx - 16) > 16 + halo || Math.abs(r - dz - 16) > 16 + halo) continue;
    expect(at(b, c - dx, r - dz)).toBe(at(a, c, r));
    shared++;
  }
  expect(shared).toBe((2 * halo + 1) * wide);
  expect(s.query([], 1, 1, 2).loaded).toEqual([a, b]);
});
