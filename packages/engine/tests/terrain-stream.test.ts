import { beforeAll, expect, test } from "bun:test";
import { og } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";

beforeAll(() => { loadNativeHost(); });

const desc = { columns: 17, rows: 17, size: { x: 64, y: 48 }, noise: { minHeight: -5, maxHeight: 8 },
  detail: { tilesX: 4, tilesZ: 3, samples: 33 } };

test("stream prioritises the eye, clips its prefetch ring and returns exact heights after eviction", () => {
  const s = og.procgen.terrainStream(desc, 1, 65536);
  const a = s.advance(0, 0, 1);
  expect(a.pending).toBe(3);
  expect(a.loaded.map(p => [p.x, p.z])).toEqual([[0, 0]]);
  const b = s.advance(0, 0, 3);
  expect(b.pending).toBe(0);
  const left = a.loaded[0].data.heights;
  const right = b.loaded[0].data.heights;
  for (let row = 0; row < 33; row++) expect(left[row * 33 + 32]).toBe(right[row * 33]);
  expect(() => s.advance(4, 1, 1)).toThrow();
  expect(() => s.advance(1, 1, 0)).toThrow();
  const c = s.advance(3, 2, 2);
  expect(c.released.length).toBe(4);
  expect(c.cachedBytes).toBeGreaterThan(0);
  expect(c.cachedBytes).toBeLessThan(4 * left.byteLength);
  const d = s.advance(0, 0, 4);
  expect(d.reused).toBe(4);
  expect(d.loaded).toEqual([...a.loaded, ...b.loaded]);
  expect(s.advance(0, 0, 1).loaded).toEqual([]);
});

test("flat macro source fits exactly one compressed tile, evicts oldest and regenerates", () => {
  const { noise, ...grid } = desc;
  const s = og.procgen.terrainStream(grid, 0, 33 * 33, new Float32Array(17 * 17));
  const a = s.advance(0, 1, 1);
  expect(s.advance(1, 1, 1).cachedBytes).toBe(1089);
  expect(s.advance(2, 1, 1).cachedBytes).toBe(1089);
  const d = s.advance(0, 1, 1);
  expect(d.reused).toBe(0);
  expect(d.loaded).toEqual(a.loaded);
  expect(s.advance(2, 1, 1).reused).toBe(1);
});
