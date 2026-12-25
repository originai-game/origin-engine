import { beforeAll, expect, test } from "bun:test";
import { og } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";

beforeAll(() => { loadNativeHost(); });

function must<T>(r: {ok:true; value:T} | {ok:false; reason:string}) {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}
const n = 41, spacing = { spacingX: 0.5, spacingZ: 0.5, columns: n, rows: n };
const tree = (x: number, z: number) => must(og.procgen.place({ ...spacing, edits: [{ kind: "pin", pins: [{ position: {x, y: 0, z}, kind: 4 }] }] })).instances;
const at = (field: Float32Array, x: number, z: number) => field[2*z*n + 2*x];
const sheds = [{ kind: 4, radius: 3, leaves: 2, twigs: 1 }];

test("leaves lie under the crown and downwind, twigs under it alone", () => {
  const plants = tree(10, 10);
  const still = must(og.procgen.litter({ ...spacing, plants, sheds }));
  expect(at(still.leaves, 10, 10)).toBeCloseTo(1 - Math.exp(-2), 3);
  expect(at(still.leaves, 13, 10)).toBeCloseTo(at(still.leaves, 10, 7), 5);
  expect(at(still.leaves, 16, 10)).toBe(0);
  const blown = must(og.procgen.litter({ ...spacing, plants, sheds, drift: { x: 2, y: 0 } }));
  expect(at(blown.leaves, 12, 10)).toBeCloseTo(at(still.leaves, 10, 10), 5);
  expect(at(blown.leaves, 7, 10)).toBeLessThan(at(blown.leaves, 13, 10));
  expect(blown.twigs).toEqual(still.twigs);
  expect(must(og.procgen.litter({ ...spacing, plants, sheds: [{ kind: 5 }] })).leaves.every(v => v === 0)).toBe(true);
});

test("it leaves the steep for the hollow, and the stream", () => {
  // A valley along z, its floor at x = 10.
  const heights = Float32Array.from({ length: n*n }, (_, i) => Math.abs((i % n)/2 - 10) * 0.9);
  const desc = { ...spacing, heights, plants: tree(10, 10), sheds };
  const lies = must(og.procgen.litter({ ...desc, slide: 0 })), slid = must(og.procgen.litter({ ...desc, slide: 1 }));
  expect(at(slid.leaves, 10, 10)).toBeGreaterThan(at(lies.leaves, 10, 10) + 0.05);
  expect(at(slid.leaves, 13, 10)).toBeLessThan(0.5 * at(lies.leaves, 13, 10));
  const swept = Float32Array.from(heights, h => h === 0 ? 1 : 0);
  expect(at(must(og.procgen.litter({ ...desc, swept })).leaves, 10, 10)).toBe(0);
  expect(og.procgen.litter({ ...desc, heights: heights.subarray(1) }).ok).toBe(false);
  expect(og.procgen.litter({ ...desc, slide: 2 }).ok).toBe(false);
});

test("a halo as wide as its reach joins two halves without a seam", () => {
  const heights = Float32Array.from({ length: n*n }, (_, i) => Math.sin((i % n) * 0.4) + Math.cos(Math.floor(i/n) * 0.3));
  const whole = must(og.procgen.litter({ ...spacing, heights, plants: tree(9, 10), sheds, drift: { x: 1, y: 0 } }));
  const halo = Math.ceil(whole.reach / 0.5), columns = 21, wide = columns + 2*halo;
  // The left half; past the whole's edge its halo repeats the edge.
  const clamp = (v: number) => Math.min(n - 1, Math.max(0, v));
  const part = must(og.procgen.litter({ ...spacing, columns, halo, heights: Float32Array.from({ length: wide * (n + 2*halo) }, (_, i) =>
    heights[clamp(Math.floor(i / wide) - halo) * n + clamp(i % wide - halo)]), plants: tree(9, 10), sheds, drift: { x: 1, y: 0 } }));
  for (let x = 14; x < columns; x++) expect(part.leaves[(20 + halo) * wide + halo + x]).toBeCloseTo(whole.leaves[20*n + x], 5);
});

test("a litter prototype comes with a few triangles that keep its outline", () => {
  const { cover, coarse, coarseErrors, far, farErrors } = must(og.procgen.landscape({
    terrain: { columns: 9, rows: 9, size: { x: 8, y: 8 } }, layers: [{ kind: 1, radius: 1 }, { kind: 2, radius: 1 }, { kind: 3, radius: 1 }],
    cover: (["litter", "twig", "gravel"] as const).map((shape, i) => ({ kind: i + 1, shape, prototype: true, size: 0.1, seed: 5 })),
  }, new Float32Array(81)));
  const extent = (p: Float32Array, k: number) => { const v = p.filter((_, i) => i % 3 === k); return Math.max(...v) - Math.min(...v); };
  for (const i of [0, 1]) {
    expect(coarse[i].indices.length).toBeLessThan(cover[i].indices.length / 8);
    expect(coarseErrors[i]).toBeGreaterThan(0);
    for (const k of [0, 2]) expect(Math.abs(extent(coarse[i].positions, k) - extent(cover[i].positions, k))).toBeLessThan(0.03);
  }
  expect(coarse[2].indices.length).toBe(0);
  // A leaf comes with a second, whose error CoverMesh takes only above the first's; a twig and a stone with none.
  expect(far[0].indices.length).toBeLessThan(coarse[0].indices.length / 2);
  expect(farErrors[0]).toBeGreaterThan(coarseErrors[0]);
  for (const i of [1, 2]) expect(far[i].indices.length + farErrors[i]).toBe(0);
});

test("litter with a plant is that plant's leaf, or a conifer's needles", () => {
  const shed = (plant: object | undefined, more: object = {}) => og.procgen.landscape({
    terrain: { columns: 9, rows: 9, size: { x: 8, y: 8 } }, layers: [{ kind: 1, radius: 1 }],
    cover: [{ kind: 1, shape: "litter", prototype: true, size: 0.1, seed: 5, dry: 0, ...(plant ? { plant } : {}), ...more }],
  }, new Float32Array(81));
  const one = (plant: object, more = {}) => { const v = must(shed(plant, more)); return { fine: v.cover[0], coarse: v.coarse[0], error: v.coarseErrors[0], far: v.far[0], farError: v.farErrors[0] }; };
  // Seen from above, each face's area; leaves barely overlap themselves.
  const area = ({ positions: p, indices }: { positions: Float32Array; indices: Uint32Array }) => {
    let sum = 0;
    for (let i = 0; i < indices.length; i += 3) {
      const [a, b, c] = [0, 1, 2].map(k => 3 * indices[i + k]);
      sum += Math.abs((p[b]-p[a])*(p[c+2]-p[a+2]) - (p[c]-p[a])*(p[b+2]-p[a+2])) / 2;
    }
    return sum;
  };
  const red = (c: Float32Array) => c.filter((_, i) => i % 3 === 0).reduce((a, b) => a + b, 0) / c.filter((_, i) => i % 3 === 1).reduce((a, b) => a + b, 0);
  const oak = one({ kind: "oak" }), birch = one({ kind: "birch" }), fir = one({ kind: "fir" }, { size: 0.02 });
  // An oak's autumn is redder than a birch's yellow; browned, they are alike.
  expect(red(oak.fine.colors)).toBeGreaterThan(1.3 * red(birch.fine.colors));
  const [brownOak, brownBirch] = ["oak", "birch"].map(kind => red(one({ kind }, { dry: 1 }).fine.colors));
  expect(Math.abs(brownOak / brownBirch - 1)).toBeLessThan(0.03);
  // The few triangles keep the leaf's area, not its stalk, and stray from it by a few millimetres in 10 cm; the fewest cut across its lobes.
  for (const { fine, coarse, error, far, farError } of [oak, birch]) {
    expect(coarse.indices.length).toBeLessThan(fine.indices.length / 10);
    expect(far.indices.length).toBeLessThan(coarse.indices.length / 2);
    for (const few of [coarse, far]) {
      expect(area(few) / area(fine)).toBeGreaterThan(0.8);
      expect(area(few) / area(fine)).toBeLessThan(1.05);
    }
    expect(error).toBeLessThan(0.007);
    expect(farError).toBeGreaterThan(error);
  }
  const bare = one({ leaves: { width: 0.68, outline: { lobes: 4, lobeDepth: 0.9 } } }), whole = one({ leaves: { width: 0.68, outline: { lobes: 0 } } });
  expect(area(bare.fine)).toBeLessThan(0.8 * area(whole.fine));
  expect(oak.farError).toBeGreaterThan(birch.farError);
  for (const few of [fir.coarse, fir.far]) expect(area(few) / area(fir.fine)).toBeCloseTo(1, 0);
  expect(fir.coarse.indices.length).toBeLessThan(fir.fine.indices.length / 8);
  expect(fir.far.indices.length).toBeLessThan(fir.coarse.indices.length / 2);
  expect(fir.farError).toBeGreaterThan(fir.error);
  expect(shed({ kind: "oak" }, { shape: "twig" }).ok).toBe(false);
  expect(shed({ kind: "cactus" }).ok).toBe(false);
});
