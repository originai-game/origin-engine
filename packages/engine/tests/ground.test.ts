import { beforeAll, expect, test } from "bun:test";
import { og } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";

beforeAll(() => { loadNativeHost(); });

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

test("a signed trail wears the input heightfield symmetrically without changing the source", () => {
  const heights = new Float32Array([2, 2, 2, 7, 7, 7]);
  const track = new Float32Array([-1, 0, 1, 0, 1, 2]);
  const d = { heights, track, columns: 3, strength: 0, depth: 1, radius: 1 };
  const h = must(og.procgen.groundRelief(d));
  expect(h[1]).toBe(1);
  expect(h[0]).toBeCloseTo(2 - 1 / Math.E, 6);
  expect(h[2]).toBe(h[0]);
  expect(h[3]).toBe(6);
  expect(heights[1]).toBe(2);
  expect(og.procgen.groundRelief({ ...d, columns: 4 }).ok).toBe(false);
  expect(og.procgen.groundRelief({ ...d, track: track.slice(1) }).ok).toBe(false);
});

test("a split UV seam keeps its separate UVs and coincident displaced edges", () => {
  const d = {
    positions: new Float32Array([0,0,0, 1,0,0, 0,1,0, 1,0,0, 1,1,0, 0,1,0]),
    indices: new Uint32Array([0,1,2, 3,4,5]),
    uvs: new Float32Array([0,0, 0,0, 0,0, 0.5,0, 0.5,0, 0.5,0]),
    heights: new Float32Array([1,-1]), columns: 2, passes: 1, edge: 1.1,
  };
  const m = must(og.procgen.barkRelief(d));
  expect(m.indices.length).toBe(12);
  expect(m.positions.slice(18,21)).toEqual(m.positions.slice(21,24));
  expect(m.normals.slice(18,21)).toEqual(m.normals.slice(21,24));
  expect(m.uvs![12]).not.toBe(m.uvs![14]);
  expect(m.positions[2]).toBeCloseTo(0.007, 6);
  expect(og.procgen.barkRelief({ ...d, indices: new Uint32Array([0,1,6]) }).ok).toBe(false);
});

test("bark interpolates a signed height profile on both sides of the wrap", () => {
  for (const u of [-0.125, 0.125, 1.125]) {
    const m = must(og.procgen.barkRelief({
      positions: new Float32Array([0,0,0, 1,0,0, 0,1,0]), indices: new Uint32Array([0,1,2]),
      uvs: new Float32Array([u,0, 0,0, 0,0]), heights: new Float32Array([1,-1]),
      columns: 2, passes: 0, depth: 0.009,
    }));
    expect(m.positions[2]).toBeCloseTo(0.0035, 6);
  }
});

test("pebbles are closed with an outward winding above and below the site", () => {
  for (let seed = 0; seed < 64; seed++) {
    const { positions: p, indices: ix } = must(og.procgen.gravel({seed, sites: new Float32Array([0,0,0,1])}));
    const edges = new Set<number>();
    const n = p.length / 3;
    for (let i = 0; i < ix.length; i += 3) {
      const a = ix[i] * 3, b = ix[i+1] * 3, c = ix[i+2] * 3;
      const volume = p[a] * (p[b+1]*p[c+2]-p[b+2]*p[c+1])
        + p[a+1] * (p[b+2]*p[c]-p[b]*p[c+2]) + p[a+2] * (p[b]*p[c+1]-p[b+1]*p[c]);
      expect(volume).toBeGreaterThan(0);
      for (let j = 0; j < 3; j++) {
        const u = ix[i+j], v = ix[i+(j+1)%3];
        if (!edges.delete(v*n+u)) edges.add(u*n+v);
      }
    }
    expect(edges.size).toBe(0);
  }
});

test("curled grass keeps its cross section perpendicular to the spine", () => {
  const { positions: p, uvs } = must(og.procgen.grassTufts({
    seed: 731, sites: new Float32Array([0, 0, 0, 0.2]), dry: 1,
  }));
  const unit = (a: number, b: number) => {
    const d = [0, 1, 2].map(k => p[b + k] - p[a + k]);
    const length = Math.hypot(...d);
    return d.map(v => v / length);
  };
  const dot = (a: number[], b: number[]) => a.reduce((v, x, k) => v + x * b[k], 0);
  let roots = 0;
  for (let i = 0; i < p.length; i += 9) {
    const v = uvs[i / 3 * 2 + 1];
    if (v === 1) roots++;
    if (v === 0 || v === 1) continue;
    const mid = i + 3;
    const tangent = unit(mid - 9, mid + 9);
    expect(Math.abs(dot(unit(i, i + 6), tangent))).toBeLessThan(0.01);
    expect(dot(unit(mid - 9, mid), unit(mid, mid + 9))).toBeGreaterThan(Math.cos(Math.PI / 18));
  }
  expect(roots).toBe(8);
});

test("ground meshes repeat by seed, stay on site and reject incomplete sites", () => {
  const d = { sites: new Float32Array([1,3,-4,0.2]), seed: 731 };
  for (const build of [og.procgen.grassTufts, og.procgen.gravel]) {
    const m = must(build(d));
    expect(m.positions).toEqual(must(build(d)).positions);
    expect(m.positions).not.toEqual(must(build({ ...d, seed: 732 })).positions);
    expect(m.uvs.length * 3).toBe(m.positions.length * 2);
    expect(m.indices.every(i => i < m.positions.length / 3)).toBe(true);
    const y = m.positions.filter((_, i) => i % 3 === 1);
    expect(Math.min(...y)).toBeLessThan(3);
    expect(Math.max(...y)).toBeGreaterThan(3);
    expect(build({ sites: d.sites.slice(1) }).ok).toBe(false);
  }
});

test("gravel tints its material instead of blackening it", () => {
  const n = 256, sites = new Float32Array(4 * n).map((_, i) => i % 4 === 3 ? 0.2 : i % 4 === 0 ? i : 0);
  for (const dry of [0, 1]) {
    const { colors } = must(og.procgen.gravel({ sites, seed: 271, dry }));
    // A mean near one leaves a stone's map as bright as it was made.
    const mean = [0, 1, 2].map(k => colors.reduce((v, c, i) => i % 3 === k ? v + c : v, 0) / (colors.length / 3));
    expect(mean[0]).toBeGreaterThan(0.7);
    expect(Math.max(...mean)).toBeLessThan(1.1);
  }
});
