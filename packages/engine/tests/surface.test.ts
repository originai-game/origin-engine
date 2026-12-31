import { beforeAll, expect, test } from "bun:test";
import { og, type SurfaceDesc } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";

beforeAll(() => { loadNativeHost(); });

function bake(desc: SurfaceDesc) {
  const result = og.procgen.surface(desc);
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

test("solid sections agree across a cut and use the actual neighbours beyond each edge", () => {
  for (const pattern of ["stone", "wood", "metal", "brick"] as const) {
    const desc = { pattern, side: 33, weathering: 0.67, seed: 0xabc00007, size: { x: 0.25, y: 0.125 } };
    const face = (x: number, origin = 0, turn = false) => bake({ ...desc, cut: {
      anchor: { x: origin, y: 0, z: 0 }, corner: { x: origin + x, y: -0.0625, z: 0.03125 },
      u: turn ? { x: 0, y: 0, z: -1 } : { x: 1, y: 0, z: 0 },
    } });
    const a = face(-0.375), b = face(-0.125), c = face(-0.125, 0, true);
    expect(face(-0.375, -4_000_000)).toEqual(a);
    expect(face(-0.125, 4_000_000)).toEqual(b);
    expect(a.albedo).not.toEqual(b.albedo);
    for (let row = 0; row < 33; row++) {
      const i = 4 * row * 33, j = i + 128;
      for (const key of ["albedo", "orm", "normal"] as const) {
        expect(a[key].slice(j, j + 4)).toEqual(b[key].slice(i, i + 4));
      }
      // The tangent plane changes at a corner, but pigment, height and finish do not.
      expect(b.albedo.slice(i, i + 4)).toEqual(c.albedo.slice(i, i + 4));
      expect(b.orm.slice(i + 1, i + 3)).toEqual(c.orm.slice(i + 1, i + 3));
    }
  }
});

test("wear polishes the original stock edge, not the edge of a new slice", () => {
  const desc = { pattern: "metal", side: 65, weathering: 1, seed: 361, size: { x: 0.25, y: 0.25 } } as const;
  const corner = { x: 0, y: -0.125, z: 0.25 };
  const stock = { x: 0.25, y: 0.25, z: 0.25 };
  const worn = bake({ ...desc, cut: { corner, stock } });
  const raw = bake({ ...desc, cut: { corner } });
  let bright = 0, rusted = 0;
  for (let row = 0; row < desc.side; row++) {
    const i = row * 4 * desc.side;
    expect(worn.orm.slice(i, i + 4)).toEqual(raw.orm.slice(i, i + 4));
    // Handling is patchy: the ridge is bright metal in stretches, rust between.
    if (worn.orm[i + 258] === 255 && worn.orm[i + 257] < raw.orm[i + 257]) bright++;
    if (worn.orm[i + 258] === 0) rusted++;
  }
  expect(bright).toBeGreaterThan(0);
  expect(rusted).toBeGreaterThan(0);
});

test("a cut far from its anchor keeps the grain of one beside it", () => {
  // Rounding a distant position would hold a texel's value over its neighbours.
  const held = (pattern: "stone" | "wood" | "metal" | "brick", x: number) => {
    const { albedo, normal } = bake({ pattern, side: 128, seed: 97, relief: 0.004, size: { x: 0.03, y: 0.03 },
      cut: { corner: { x, y: x, z: x }, u: { x: 0, y: 0, z: 1 } } });
    let same = 0;
    for (let i = 4; i < albedo.length; i += 4)
      if (albedo[i] === albedo[i - 4] && albedo[i + 3] === albedo[i - 1] && normal[i] === normal[i - 4]) same++;
    return same / (128 * 128);
  };
  for (const pattern of ["stone", "wood", "metal", "brick"] as const)
    expect(held(pattern, 500_000)).toBeLessThan(held(pattern, 0.4) + 0.1);
  expect(og.procgen.surface({ pattern: "stone", cut: { corner: { x: 2e6, y: 0, z: 0 } } }).ok).toBe(false);
});

test("growth rings differ in width and lie off centre", () => {
  // Read the end grain along a line through the pith, both ways out.
  const side = 512, extent = 0.2;
  const line = (turn: number) => {
    const { albedo } = bake({ pattern: "wood", side, seed: 97, weathering: 0, size: { x: extent, y: extent },
      cut: { corner: { x: 0, y: 0, z: 0 }, u: { x: turn, y: 0, z: 0 }, v: { x: 0, y: 0, z: 1 } } });
    // Average a few fibres, then find the sharp winter edges.
    const value = Array.from({ length: side }, (_, x) => {
      let sum = 0;
      for (let y = 0; y < 8; y++) sum += albedo[4 * (y * side + x)];
      return sum / 8;
    });
    const edges: number[] = [];
    for (let x = 20; x < side - 3; x++)
      if (value[x + 3] - value[x] > 12 && x - (edges.at(-1) ?? -10) > 6) edges.push(x);
    return edges;
  };
  const right = line(1), left = line(-1);
  const widths = right.slice(1).map((x, i) => x - right[i]).sort((a, b) => a - b);
  expect(widths.length).toBeGreaterThan(8);
  expect(widths.at(-2)!).toBeGreaterThan(widths[1] * 1.5);
  expect(right.length).toBeGreaterThan(left.length * 1.2);
});

test("a cut round an outline continues the faces it meets and refuses a wrong length", () => {
  // Two walls of a block, one bent image: each half is the flat cut of its wall.
  const side = 129, half = 0.2, height = 0.1, at = { x: 3, y: 1, z: 2 };
  const desc = { pattern: "metal", seed: 7, side, relief: 0.003, weathering: 0.7 } as const;
  const bent = (x: number): SurfaceDesc => ({ ...desc, size: { x, y: height }, cut: {
    corner: at, u: { x: 1, y: 0, z: 0 }, v: { x: 0, y: 0, z: 1 }, outline: [{ x: 0, y: 0 }, { x: half, y: 0 }, { x: half, y: half }] } });
  const whole = bake(bent(2 * half));
  // Anticlockwise from above the x axis: +x, then +y, with the rows along +z.
  const walls = [
    { corner: at, u: { x: 1, y: 0, z: 0 }, v: { x: 0, y: 0, z: 1 } },
    { corner: { ...at, x: at.x + half }, u: { x: 0, y: 1, z: 0 }, v: { x: 0, y: 0, z: 1 } },
  ].map(cut => bake({ ...desc, size: { x: half, y: height }, cut }));
  let compared = 0;
  for (const [k, wall] of walls.entries()) for (let y = 0; y < side; y++) for (let x = 0; x < 64; x++) {
    // Twice as many texels cover the flat wall, so every second one coincides.
    const a = 4 * (y * side + 64 * k + x), b = 4 * (y * side + 2 * x);
    for (let c = 0; c < 4; c++) if (Math.abs(whole.albedo[a + c] - wall.albedo[b + c]) > 1) throw new Error(`wall ${k} at ${x}, ${y}`);
    compared++;
  }
  expect(compared).toBe(2 * 64 * side);
  expect(og.procgen.surface(bent(half)).ok).toBe(false);
});

test("a cut refuses patterns without a solid and an invalid frame", () => {
  expect(og.procgen.surface({ pattern: "soil", cut: {} }).ok).toBe(false);
  expect(og.procgen.surface({ pattern: "stone", cut: { v: { x: 1, y: 0, z: 0 } } }).ok).toBe(false);
});

test("granite's crystals and sandstone's beds keep their metres whatever the repeat", () => {
  // How far apart two texels lie before they differ, along v, in metres.
  const reach = (pattern: "granite" | "sandstone", metres: number, grain: number) => {
    const side = 512 * metres, { albedo } = bake({ pattern, side, seed: 29, grain, relief: 0, size: { x: metres, y: metres } });
    const at = (x: number, y: number) => albedo[4 * (y % side * side + x) + 1]!;
    let mean = 0, square = 0;
    for (let i = 1; i < albedo.length; i += 4) { mean += albedo[i]!; square += albedo[i]! ** 2; }
    mean /= side * side;
    const variance = square / (side * side) - mean * mean;
    for (let step = 1; step < side / 2; step++) {
      let sum = 0;
      for (let y = 0; y < side; y += 5) for (let x = 0; x < side; x += 5) sum += (at(x, y) - mean) * (at(x, y + step) - mean);
      if (sum / Math.ceil(side / 5) ** 2 < 0.3 * variance) return step * metres / side;
    }
    throw new Error("never differs");
  };
  for (const [pattern, grain] of [["granite", 0.016], ["sandstone", 0.06]] as const) {
    const small = reach(pattern, 0.5, grain), large = reach(pattern, 1, grain);
    expect(large / small).toBeGreaterThan(0.8);
    expect(large / small).toBeLessThan(1.25);
    expect(reach(pattern, 0.5, grain * 2) / small).toBeGreaterThan(1.35);
  }
  // None given is no licence to grow with the repeat: granite's are 4 mm.
  const metre = { pattern: "granite", side: 256, seed: 29, size: { x: 1, y: 1 } } as const;
  expect(bake(metre)).toEqual(bake({ ...metre, grain: 0.004 }));
});

test("a grain finer than a texel averages to one colour, and only stone of grains takes one", () => {
  const spread = (grain: number) => {
    const { albedo } = bake({ pattern: "granite", side: 128, seed: 29, grain, size: { x: 2, y: 2 }, relief: 0 });
    const v = albedo.filter((_, i) => i % 4 === 1), mean = v.reduce((a, b) => a + b, 0) / v.length;
    return Math.sqrt(v.reduce((a, b) => a + (b - mean) ** 2, 0) / v.length);
  };
  expect(spread(0.002)).toBeLessThan(0.6 * spread(0.08));
  for (const d of [{ pattern: "granite", grain: -1 }, { pattern: "granite", grain: 0.6 }, { pattern: "wood", grain: 0.01 }, { pattern: "stone", grain: 0.01, cut: {} }] as const)
    expect(og.procgen.surface(d).ok).toBe(false);
});

test("laminated sandstone stands in leaves as thick as its grain, and nothing else takes it", () => {
  const side = 256, desc = { pattern: "sandstone", side, seed: 7, size: { x: 1, y: 1 }, grain: 0.05 } as const;
  // How far the height steps from a row to the next, and from a column to the next.
  const steps = (lamination: number) => {
    const { albedo } = bake({ ...desc, lamination }), at = (x: number, y: number) => albedo[4 * (y % side * side + x % side) + 3]!;
    let up = 0, along = 0;
    for (let y = 0; y < side; y++) for (let x = 0; x < side; x++) { up += Math.abs(at(x, y + 3) - at(x, y)); along += Math.abs(at(x + 3, y) - at(x, y)); }
    return up / along;
  };
  expect(steps(1)).toBeGreaterThan(1.5 * steps(0));
  for (const d of [{ ...desc, lamination: 1.1 }, { pattern: "stone", lamination: 0.5 }, { pattern: "sandstone", lamination: 0.5, cut: {} }] as const)
    expect(og.procgen.surface(d).ok).toBe(false);
});

test("clear timber has none of the dark hearts of knots, and nothing else takes knots", () => {
  const darkest = (knots?: number) => bake({ pattern: "wood", side: 128, seed: 7, color: { r: 0.4, g: 0.4, b: 0.4 }, ...(knots === undefined ? {} : { knots }) }).albedo.reduce((least, v, i) => i % 4 === 0 ? Math.min(least, v) : least, 255);
  expect(darkest(1)).toBe(darkest());
  expect(darkest(0)).toBeGreaterThan(1.2 * darkest(1));
  for (const d of [{ pattern: "wood", knots: 1.1 }, { pattern: "stone", knots: 0.5 }, { pattern: "wood", knots: 0.5, cut: {} }] as const)
    expect(og.procgen.surface(d).ok).toBe(false);
});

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
      // Green is up the image, whose rows run down.
      const b = (height(x, y + 1) - height(x, y - 1)) / (2 * size.y / side);
      const j = 4 * (y * side + x);
      const n = [0, 1, 2].map(k => normal[j + k] / 127.5 - 1);
      expect(Math.abs(Math.hypot(...n) - 1)).toBeLessThan(0.007);
      // One height byte of uncertainty in the difference, plus normal quantization.
      expect(Math.abs(n[0] - n[2] * a)).toBeLessThan(0.011 + 0.004 * (1 + Math.abs(a)));
      expect(Math.abs(n[1] - n[2] * b)).toBeLessThan(0.004 + 0.004 * (1 + Math.abs(b)));
    }
  }
});

test("dry rock is too rough to mirror what is round it", () => {
  // The renderer traces reflections on what is smoother than 0.6.
  for (const pattern of ["stone", "granite", "sandstone"] as const) for (const weathering of [0, 0.7]) {
    const { orm } = bake({ pattern, side: 128, seed: 84, weathering });
    const smooth = orm.filter((v, i) => i % 4 === 1 && v < 0.6 * 255).length / (128 * 128);
    // Mica alone glints.
    expect(smooth).toBeLessThan(0.1);
  }
});

test("wetting darkens a surface and lays a film in its hollows without moving pores or changing mineral identity", () => {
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
    // Fairly wet, only the deepest hollows are under water; the crests are damp.
    const damp = bake({ ...desc, moisture: 0.8 });
    const heights = dry.albedo.filter((_, i) => i % 4 === 3).sort();
    const [low, high] = [heights[heights.length / 50 | 0]!, heights[heights.length * 0.75 | 0]!];
    const kept = (within: (h: number) => boolean) => {
      let [now, before] = [0, 0];
      for (let i = 0; i < damp.orm.length; i += 4) if (within(dry.albedo[i + 3]!)) {
        now += damp.orm[i + 1]!; before += dry.orm[i + 1]!;
      }
      return now / before;
    };
    if (pattern === "stone") {
      expect(kept(h => h <= low)).toBeLessThan(0.55);
      expect(kept(h => h >= high)).toBeGreaterThan(0.85);
    }
  }
});

test("dry sand lies in rough ripples and wet sand is packed dark, flat and smooth", () => {
  const desc = { pattern: "sand", side: 256, seed: 11, size: { x: 2, y: 2 }, relief: 0.012 } as const;
  const measure = (moisture: number) => {
    const { albedo, normal, orm } = bake({ ...desc, moisture });
    let [tone, slope, rough] = [0, 0, 0];
    for (let i = 0; i < albedo.length; i += 4) {
      tone += albedo[i + 1]!; rough += orm[i + 1]!;
      slope += Math.abs(normal[i + 1]! / 127.5 - 1);
    }
    const n = albedo.length / 4;
    return { tone: tone / n, slope: slope / n, rough: rough / n / 255 };
  };
  const dry = measure(0), wet = measure(0.7);
  expect(dry.rough).toBeGreaterThan(0.85);
  expect(wet.rough).toBeLessThan(0.6);
  expect(wet.tone).toBeLessThan(dry.tone * 0.8);
  expect(wet.slope).toBeLessThan(dry.slope * 0.5);
});

test("stylizing pigment preserves displacement, normals, occlusion and finish", () => {
  for (const pattern of ["sandstone", "granite", "marble", "wood", "brick", "concrete", "asphalt", "metal", "cloth", "leather", "snow", "sand", "ice", "plaster", "boards", "tiles"] as const) {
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
