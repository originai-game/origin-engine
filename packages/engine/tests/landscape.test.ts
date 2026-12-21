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

test("stone banks change the ground, keep pin offsets and leave distant heights alone", () => {
  const terrain = { columns: 65, rows: 17, size: { x: 2, y: 1 }, seed: 81 };
  const heights = new Float32Array(65 * 17);
  const recipe: LandscapeDesc = {
    terrain, soilRelief: 0.03,
    edits: [{ kind: "pin", pins: [
      { kind: 1, position: { x: 1, y: 0, z: 0.5 } },
      { kind: 2, position: { x: 1.1875, y: 0.125, z: 0.5 } },
    ] }],
    cover: [{ kind: 1, shape: "gravel", size: 0.225 }],
  };
  const a = must(og.procgen.landscape(recipe, heights));
  const b = must(og.procgen.landscape({ ...recipe, weathering: 1 }, heights));
  const h = b.terrain.heights;
  expect(a.terrain.heights).not.toEqual(heights);
  expect(h[0]).toBe(a.terrain.heights[0]);
  expect(h[8*65+38] - a.terrain.heights[8*65+38]).toBeCloseTo(0.021375, 5);
  expect(b.terrain.maxHeight).toBe(Math.max(...h));
  expect(b.terrain.minHeight).toBe(Math.min(...h));
  const bytes = b.placement.instances;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const at = view.getUint16(26, true) === 2 ? 0 : 32;
  expect(view.getFloat32(at+4, true)).toBeCloseTo(h[8*65+38]+0.125, 6);
  expect(b.cover[0].positions).not.toEqual(a.cover[0].positions);
  expect(og.procgen.landscape({ ...recipe, weathering: 2 }, heights).ok).toBe(false);
});

test("one local prototype replaces all stone copies without changing sediment or placement", () => {
  const terrain = { columns: 33, rows: 33, size: { x: 1, y: 1 } };
  const heights = new Float32Array(33 * 33);
  const sites = [0.25, 0.75].map(x => ({ position: { x, y: 0, z: 0.5 }, scale: 1.25 }));
  const build = (prototype:boolean) => must(og.procgen.landscape({
    terrain, weathering: 1, edits: [{ kind: "pin", pins: sites }],
    cover: [{ prototype, shape: "gravel", seed: 81, size: 0.125 }],
  }, heights));
  const a = build(false), b = build(true);
  expect(b.placement).toEqual(a.placement);
  expect(b.terrain.heights).toEqual(a.terrain.heights);
  expect(b.cover[0].indices.length * 2).toBe(a.cover[0].indices.length);
  expect(b.cover[0].positions.every(x => Math.abs(x) < 0.2)).toBe(true);
});

test("botanical flowers keep wind anchors, separate petals from veins and preserve coverage", () => {
  const d = { kind: "daisy", seed: 5385 } as const;
  const a = must(og.procgen.plant(d));
  const b = must(og.procgen.plant({ ...d, botanical: true }));
  expect(a.textures.finish).toBeNull();
  expect(b.flowerCount).toBeGreaterThan(0);
  expect(b.flowerCount).toBe(a.flowerCount);
  expect(b.leafCount).toBe(a.leafCount);
  expect(b.levels[0].error).toBeGreaterThan(0);
  expect(b.levels[0].leaves!.indices.length).toBeLessThan(b.leaves!.indices.length);
  const m = b.leaves!;
  expect(m.indices.length).toBeGreaterThan(a.leaves!.indices.length);
  expect(m.windLeaf.length * 3).toBe(m.positions.length * 4);
  expect(m.normals.every(Number.isFinite)).toBe(true);
  expect(m.indices.every(i => 3*i < m.positions.length)).toBe(true);
  for (const u of [0.25,0.75]) expect(m.uvs.some((x,i) => i%2 === 0 && x === u)).toBe(true);
  const { side, rgba } = b.textures.finish!;
  const depth = (u:number) => rgba[4*(side*side/2+side*u)];
  expect(depth(0.25)).toBeGreaterThan(depth(0.125));
  expect(depth(0.25)).toBeGreaterThan(depth(0.75));
  expect(b.textures.leaves!.rgba.every((x,i) => i%4 !== 3 || x === 255)).toBe(true);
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
