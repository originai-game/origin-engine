import { beforeAll, expect, test } from "bun:test";
import { og } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";

beforeAll(() => { loadNativeHost(); });

function must<T>(r: {ok:true; value:T} | {ok:false; reason:string}) {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}

const columns = 129, rows = 65, size = { x: 128, y: 64 };
const heights = Float32Array.from({length:columns * rows}, (_, i) => {
  const x = i % columns, z = Math.floor(i / columns);
  return 18 - 0.08 * x + Math.abs(z - 32) * 0.37 + (x < 60 ? 14 : 0);
});

test("a basin keeps cut ground, channel stations, fall landings and shores in the same frame", () => {
  const desc = { columns, rows, size, stages: [{ kind: "water", source: 480, minLength: 4, width: 1.8 }] } as const;
  const b = must(og.procgen.basin(desc, heights));
  expect(b.terrain).toEqual(must(og.procgen.heightmap(desc, heights)));
  expect(b.shore?.length).toBe(columns * rows);
  expect(b.shore!.some(x => x === 0)).toBe(true);
  expect(b.water.rivers.some(r => r.falls.length > 0)).toBe(true);
  for (const r of b.water.rivers) {
    const p = r.stations;
    expect(p.length % 8).toBe(0);
    expect(p.every(Number.isFinite)).toBe(true);
    for (const index of r.falls) {
      const i = index * 8;
      expect(p[i+1] - p[i+9]).toBeGreaterThanOrEqual(Math.hypot(p[i] - p[i+8], p[i+2] - p[i+10]) - 0.0001);
    }
  }
});

test("bedded faces keep their layer, indexed normals and UVs separate from the heightfield", () => {
  const b = must(og.procgen.basin({ columns, rows, size, stages: [
    { kind: "thermal", iterations: 2, strata: { thickness: 1.6, dip: 9 } },
    { kind: "cliffs", slope: 42, height: 3, layer: 2 },
  ] }, heights));
  expect(b.scree?.length).toBe(heights.length);
  expect(b.cliffs.length).toBeGreaterThan(0);
  for (const {layer, mesh} of b.cliffs) {
    expect(layer).toBe(2);
    expect(mesh.indices.every(i => 3*i < mesh.positions.length)).toBe(true);
    expect(mesh.normals.length).toBe(mesh.positions.length);
    expect(mesh.uvs.length*3).toBe(mesh.positions.length*2);
  }
  expect(b.water).toEqual({ size, sea: null, rivers: [], lakes: [] });
  expect(b.shore).toBeNull();
  expect(og.procgen.basin({ columns, rows, size }, heights.subarray(1)).ok).toBe(false);
});
