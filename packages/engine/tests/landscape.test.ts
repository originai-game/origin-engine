import { beforeAll, expect, test } from "bun:test";
import { og, type LandscapeDesc } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";

beforeAll(() => { loadNativeHost(); });

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

test("a recipe restores all material pages and uses the requested channel on the final terrain", () => {
  const terrain = {
    columns: 33, rows: 17, size: { x: 8, y: 6 }, seed: 5381, noise: { maxHeight: 2 },
    stages: [{ kind: "materials", rules: [
      { layer: 0, bands: [{ input: "height", max: 1 }] },
      { layer: 5, bands: [{ input: "height", min: 1 }] },
    ] }],
  } as const;
  const layer = { seed: 621, kind: 17, radius: 0.35, density: [{ field: 6, min: 0.6, max: 1 }] };
  const recipe = { terrain, layers: [layer] };
  const a = must(og.procgen.landscape(recipe));
  const h = must(og.procgen.heightmap(terrain));
  expect(a.terrain).toEqual(h);
  const fields = h.heights.map((_, i) => h.control![4 * (h.heights.length + i) + 1] / 255);
  const b = must(og.procgen.place({
    columns: 33, rows: 17, spacingX: 0.25, spacingZ: 0.375, heights: h.heights, fields,
    layers: [{ ...layer, density: [{ field: 0, min: 0.6, max: 1 }] }],
  }));
  expect(b.count).toBeGreaterThan(0);
  expect(a.placement).toEqual(b);
  expect(must(og.procgen.landscape(JSON.parse(JSON.stringify(recipe))))).toEqual(a);
  expect(must(og.procgen.landscape({ ...recipe, terrain: { ...terrain, seed: 84671 } })).terrain.heights).not.toEqual(h.heights);
});

test("detail uses unquantized pinned scale, altitude and independent shape streams", () => {
  const heights = new Float32Array(9).fill(2);
  const recipe: LandscapeDesc = {
    terrain: { columns: 3, rows: 3, size: { x: 4, y: 2 } },
    edits: [{ kind: "pin", pins: [
      { kind: 1, position: { x: 1, y: 0.25, z: 1 }, scale: 1.0001 },
      { kind: 2, position: { x: 3, y: 0, z: 0.5 } },
    ] }],
    cover: [{ kind: 2, shape: "gravel", size: 0.125, seed: 43 }, { kind: 1, shape: "grass", size: 0.25, seed: 7 }, { kind: 5 }],
  };
  const a = must(og.procgen.landscape(recipe, heights));
  expect(a.placement.count).toBe(2);
  expect(a.cover[0]).toEqual(must(og.procgen.gravel({ sites: new Float32Array([3, 2, 0.5, 0.125]), seed: 43 })));
  expect(a.cover[1]).toEqual(must(og.procgen.grassTufts({ sites: new Float32Array([1, 2.25, 1, 0.250025]), seed: 7 })));
  expect(a.cover[2].indices.length).toBe(0);
});

test("a centred terrain cut removes corner-relative pins before growing their meshes", () => {
  const a = must(og.procgen.landscape({
    terrain: { columns: 17, rows: 9, size: { x: 8, y: 4 }, stages: [
      { kind: "edit", edits: [{ kind: "hole", area: { centre: { x: -2, y: 1 }, radius: 0.8 } }] },
    ] },
    edits: [{ kind: "pin", pins: [{ position: { x: 2.25, y: 0, z: 3.25 } }, { position: { x: 6.25, y: 0, z: 1.25 } }] }],
    cover: [{ shape: "gravel", size: 0.125 }],
  }, new Float32Array(17 * 9)));
  expect(a.placement.count).toBe(1);
  expect(a.cover[0]).toEqual(must(og.procgen.gravel({ sites: new Float32Array([6.25, 0, 1.25, 0.125]) })));
});

test("bad rules and over-budget recipes fail instead of thinning the landscape", () => {
  const terrain = { columns: 9, rows: 9, noise: {}, size: { x: 4, y: 4 } };
  expect(og.procgen.landscape({ terrain, cover: [{ kind: 1 }, { kind: 1 }] }).ok).toBe(false);
  const pins = Array.from({ length: 4097 }, () => ({ kind: 1 }));
  const overflow = og.procgen.landscape({ terrain, edits: [{ kind: "pin", pins: [...pins, ...pins.map(() => ({ kind: 2 }))] }], cover: [{ kind: 1 }, { kind: 2 }] });
  expect(overflow.ok ? "" : overflow.reason).toContain("8192");
  expect(og.procgen.landscape({ terrain, layers: [{ scaleField: 1 }] }).ok).toBe(false);
  expect(og.procgen.landscape({ terrain: { ...terrain, columns: 4097, rows: 4097 } }).ok).toBe(false);
  expect(og.procgen.landscape({ terrain, cover: [{ dry: -1 }] }).ok).toBe(false);
});
