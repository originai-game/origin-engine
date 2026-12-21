import { beforeAll, expect, test } from "bun:test";
import { og, type SurfaceDesc } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";

beforeAll(() => { loadNativeHost(); });

function bake(desc: SurfaceDesc) {
  const result = og.procgen.surface(desc);
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

test("moss weathering changes exposed tips without tinting the low mat", () => {
  const desc = { pattern: "moss", side: 128, seed: 413 } as const;
  const fresh = bake({ ...desc, weathering: 0 }).albedo;
  const aged = bake({ ...desc, weathering: 1 }).albedo;
  let tips = 0;
  for (let i = 0; i < fresh.length; i += 4) {
    if (fresh[i + 3] < 132) expect(aged.subarray(i, i + 4)).toEqual(fresh.subarray(i, i + 4));
    if (fresh[i + 3] > 180 && aged[i] > fresh[i] && aged[i + 1] < fresh[i + 1]) tips++;
  }
  expect(tips).toBeGreaterThan(0);
});

test("the normal follows the albedo height across both wrapped edges in metres", () => {
  const side = 65, size = { x: 0.25, y: 0.75 }, relief = 0.02;
  const { albedo, normal } = bake({ side, size, relief, seed: 128 });
  const height = (x: number, y: number) =>
    albedo[4 * (((y + side) % side) * side + (x + side) % side) + 3] * relief / 255;
  for (let i = 0; i < side; i++) {
    for (const [x, y] of [[0, i], [i, 0], [side - 1, i], [i, side - 1]]) {
      const a = (height(x - 1, y) - height(x + 1, y)) / (2 * size.x / side);
      const b = (height(x, y - 1) - height(x, y + 1)) / (2 * size.y / side);
      const j = 4 * (y * side + x);
      const n = [0, 1, 2].map(k => normal[j + k] / 127.5 - 1);
      expect(Math.abs(Math.hypot(...n) - 1)).toBeLessThan(0.007);
      // One height byte of uncertainty in the difference, plus normal quantization.
      expect(Math.abs(n[0] - n[2] * a)).toBeLessThan(0.011 + 0.004 * (1 + Math.abs(a)));
      expect(Math.abs(n[1] - n[2] * b)).toBeLessThan(0.004 + 0.004 * (1 + Math.abs(b)));
    }
  }
});

test("wetting changes reflectance and roughness without moving pores or changing mineral identity", () => {
  for (const pattern of ["stone", "soil", "blade", "alluvium", "moss"] as const) {
    const desc = { side: 64, pattern, seed: 5381 };
    const dry = bake(desc), wet = bake({ ...desc, moisture: 1 });
    expect(bake(desc)).toEqual(dry);
    expect(bake({ ...desc, seed: 84671 }).albedo).not.toEqual(dry.albedo);
    expect(wet.normal).toEqual(dry.normal);
    expect(wet.orm.length).toBe(64 * 64 * 4);
    for (let i = 0; i < wet.orm.length; i += 4) {
      expect(wet.albedo[i]).toBeLessThanOrEqual(dry.albedo[i]);
      expect(wet.albedo[i + 3]).toBe(dry.albedo[i + 3]);
      expect(wet.orm[i]).toBe(dry.orm[i]);
      expect(wet.orm[i + 1]).toBeLessThan(dry.orm[i + 1]);
      expect(wet.orm[i + 2]).toBe(0);
      expect(wet.orm[i + 3]).toBe(255);
    }
  }
});

test("stylizing pigment preserves displacement, normals, occlusion and finish", () => {
  for (const pattern of ["sandstone", "granite", "marble", "wood", "brick", "concrete", "asphalt", "metal", "cloth", "leather", "snow", "ice"] as const) {
    const desc = { pattern, side: 63, weathering: 0.72, seed: 5381 };
    const continuous = bake(desc), graphic = bake({ ...desc, bands: 4 });
    expect(continuous.normal).toEqual(graphic.normal);
    expect(continuous.orm).toEqual(graphic.orm);
    expect(continuous.albedo).not.toEqual(graphic.albedo);
    expect(continuous.albedo.filter((_, i) => i % 4 === 3)).toEqual(graphic.albedo.filter((_, i) => i % 4 === 3));
    const palette = new Set<number>();
    for (let i = 0; i < graphic.albedo.length; i += 4) {
      const [r, g, b] = graphic.albedo.subarray(i, i + 3);
      palette.add((r << 16) | (g << 8) | b);
      if (pattern === "metal") expect(g).toBeGreaterThan(0);
    }
    expect(palette.size).toBeLessThanOrEqual(4);
    expect(continuous.normal).not.toEqual(bake({ ...desc, seed: 5382 }).normal);
  }
});

test("oxide replaces reflective metal with rough dielectric patches, not a uniform fade", () => {
  const fresh = bake({ pattern: "metal", side: 64 });
  const worn = bake({ pattern: "metal", side: 64, weathering: 0.8 });
  const metal = worn.orm.filter((_, i) => i % 4 === 2);
  expect(metal.includes(0)).toBe(true);
  expect(metal.includes(255)).toBe(true);
  for (let i = 2; i < worn.orm.length; i += 4) {
    expect(fresh.orm[i]).toBe(255);
    if (worn.orm[i] === 0) expect(worn.orm[i - 1]).toBeGreaterThan(fresh.orm[i - 1]);
  }
});

test("zero relief is flat and invalid recipes fail before allocation", () => {
  const { normal, orm } = bake({ side: 32, relief: 0 });
  expect(normal.every((v, i) => v === (i % 4 < 2 ? 128 : 255))).toBe(true);
  expect(orm.every((v, i) => i % 4 !== 0 || v === 255)).toBe(true);
  for (const d of [{ side: 31 }, { side: 2049 }, { size: { x: 0, y: 1 } }, { relief: -1 }, { moisture: 1.1 }, { weathering: -0.1 }, { bands: 1 }, { bands: 33 }]) {
    expect(og.procgen.surface(d).ok).toBe(false);
  }
});
