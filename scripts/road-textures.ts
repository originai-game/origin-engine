// Tileable road textures: asphalt and gravel, albedo/normal/mr/ao PNGs.
//
// Run from the repository root:
// bun scripts/road-textures.ts tests/fixtures/settlement-slope/assets/textures
//
// Each stone is a cell of a periodic Voronoi diagram, its top the lowest
// of a few tilted planes through its middle (a crushed stone's facets), its
// edge falling to the joint over the cell's border distance (F2 - F1), so
// stones read angular, faceted and sharp-edged under a low sun, never as
// the smooth domes a sqrt(1 - r²) profile gives. Fines fill the joints up
// to a level, so the stones sit in the bed instead of on it.

import { writeFileSync } from "node:fs";
import { encodePngBest } from "../packages/engine/src/node/png.ts";

const N = 512;

function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Periodic value noise with `cells` lattice cells across the tile, -1..1. */
function valueNoise(cells: number, seed: number): Float64Array {
  const r = rng(seed);
  const lattice = Float64Array.from({ length: cells * cells }, () => r() * 2 - 1);
  const out = new Float64Array(N * N);
  const s = (t: number) => t * t * (3 - 2 * t);
  for (let y = 0; y < N; y++) {
    for (let x = 0; x < N; x++) {
      const fx = (x / N) * cells, fy = (y / N) * cells;
      const ix = Math.floor(fx), iy = Math.floor(fy);
      const tx = s(fx - ix), ty = s(fy - iy);
      const at = (i: number, j: number) => lattice[(j % cells) * cells + (i % cells)]!;
      const a = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * tx;
      const b = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * tx;
      out[y * N + x] = a + (b - a) * ty;
    }
  }
  return out;
}

/** Octaves of value noise from `cells` up, each twice as fine and half as strong. */
function fbm(cells: number, octaves: number, seed: number): Float64Array {
  const out = new Float64Array(N * N);
  let amp = 1, total = 0;
  for (let o = 0; o < octaves; o++) {
    const n = valueNoise(cells << o, seed + o * 7919);
    for (let i = 0; i < out.length; i++) out[i]! += n[i]! * amp;
    total += amp;
    amp *= 0.5;
  }
  for (let i = 0; i < out.length; i++) out[i]! /= total;
  return out;
}

interface Stones {
  /** Texels above the bed. */
  height: Float64Array;
  /** Each texel's stone tone, -1..1, and how far it stands out of the fill, 0..1. */
  tone: Float64Array;
  exposed: Float64Array;
}

/**
 * A periodic bed of angular stones: `grid` jittered seeds a side; each stone
 * up to `top` texels tall, its top `facets` planes sloping down from its
 * middle by up to `slope` per texel with a random tilt, its edge falling
 * to the joint with gradient `edge` from the cell border; fines filling
 * every joint to `fill` texels. Each stone stands back from its cell's
 * border by up to about `gap` texels; a share `empty` of cells is bare bed.
 */
function stones(grid: number, top: [number, number], facets: number, slope: number, edge: number, fill: number, gap: number, empty: number, seed: number): Stones {
  const r = rng(seed);
  const cell = N / grid;
  interface Seed { x: number; y: number; h: number; tone: number; inset: number; tilt: [number, number]; planes: [number, number, number][] }
  const seeds: Seed[] = [];
  for (let j = 0; j < grid; j++) {
    for (let i = 0; i < grid; i++) {
      const planes: [number, number, number][] = [];
      const turn = r() * Math.PI * 2;
      for (let k = 0; k < facets; k++) {
        const a = turn + (k / facets) * Math.PI * 2 + (r() - 0.5) * 0.9;
        planes.push([Math.cos(a), Math.sin(a), slope * (0.35 + 0.65 * r())]);
      }
      const ta = r() * Math.PI * 2, tm = slope * 0.6 * r();
      seeds.push({
        x: (i + 0.075 + 0.85 * r()) * cell,
        y: (j + 0.075 + 0.85 * r()) * cell,
        h: top[0] + (top[1] - top[0]) * r(),
        tone: r() * 2 - 1,
        // How far it stands back from its cell's border (loose stones
        // never fill their cells), or a cell of bare bed.
        inset: r() < empty ? Infinity : gap * (0.2 + 1.6 * r() * r()),
        tilt: [Math.cos(ta) * tm, Math.sin(ta) * tm],
        planes,
      });
    }
  }
  const height = new Float64Array(N * N);
  const tone = new Float64Array(N * N);
  const exposed = new Float64Array(N * N);
  for (let y = 0; y < N; y++) {
    const cj = Math.floor(y / cell);
    for (let x = 0; x < N; x++) {
      const ci = Math.floor(x / cell);
      let d1 = Infinity, d2 = Infinity, best: Seed | undefined, bx = 0, by = 0;
      for (let dj = -2; dj <= 2; dj++) {
        for (let di = -2; di <= 2; di++) {
          const gi = ci + di, gj = cj + dj;
          const s = seeds[((gj % grid) + grid) % grid * grid + ((gi % grid) + grid) % grid]!;
          // The seed's copy in this neighbour (the tile wraps).
          const sx = s.x + Math.floor(gi / grid) * N, sy = s.y + Math.floor(gj / grid) * N;
          const d = Math.hypot(x - sx, y - sy);
          if (d < d1) { d2 = d1; d1 = d; best = s; bx = x - sx; by = y - sy; }
          else if (d < d2) d2 = d;
        }
      }
      const s = best!;
      // The lowest of the facets, each a plane down from the top.
      let roof = Infinity;
      for (const [px, py, m] of s.planes) roof = Math.min(roof, s.h - m * Math.max(0, px * bx + py * by));
      roof += s.tilt[0] * bx + s.tilt[1] * by;
      // Half the F2 - F1 gap is about the distance to the cell's border.
      const rim = edge * (0.5 * (d2 - d1) - s.inset);
      const stone = Math.max(0, Math.min(roof, rim));
      const i = y * N + x;
      height[i] = Math.max(stone, fill);
      tone[i] = s.tone;
      exposed[i] = Math.min(1, Math.max(0, (stone - fill) / Math.max(0.35 * fill, 0.5)));
    }
  }
  return { height, tone, exposed };
}

/** A periodic box blur of `radius` texels, three passes (about a Gaussian). */
function blur(a: Float64Array, radius: number): Float64Array {
  let cur = a;
  for (let pass = 0; pass < 3; pass++) {
    for (const horizontal of [true, false]) {
      const out = new Float64Array(N * N);
      for (let l = 0; l < N; l++) {
        let sum = 0;
        const at = (k: number) => cur[horizontal ? l * N + ((k + N) % N) : ((k + N) % N) * N + l]!;
        for (let k = -radius; k <= radius; k++) sum += at(k);
        for (let k = 0; k < N; k++) {
          out[horizontal ? l * N + k : k * N + l] = sum / (2 * radius + 1);
          sum += at(k + radius + 1) - at(k - radius);
        }
      }
      cur = out;
    }
  }
  return cur;
}

const srgb = (v: number) => {
  const c = Math.min(1, Math.max(0, v));
  return Math.round((c <= 0.0031308 ? c * 12.92 : 1.055 * Math.pow(c, 1 / 2.4) - 0.055) * 255);
};

function save(out: string, name: string, albedo: (i: number) => [number, number, number], h: Float64Array, rough: (i: number) => number, strength: number): void {
  const img = (f: (i: number) => [number, number, number]) => {
    const rgba = new Uint8Array(N * N * 4);
    for (let i = 0; i < N * N; i++) {
      const [r, g, b] = f(i);
      rgba.set([r, g, b, 255], i * 4);
    }
    return encodePngBest({ width: N, height: N, rgba });
  };
  writeFileSync(`${out}/${name}.png`, img(i => albedo(i).map(srgb) as [number, number, number]));
  // glTF: red right, green up the image (rows run down), blue out.
  writeFileSync(`${out}/${name}-n.png`, img(i => {
    const x = i % N, y = (i - x) / N;
    const at = (u: number, v: number) => h[((v + N) % N) * N + ((u + N) % N)]!;
    const dx = (at(x + 1, y) - at(x - 1, y)) * 0.5 * strength;
    const dy = (at(x, y + 1) - at(x, y - 1)) * 0.5 * strength;
    const len = Math.hypot(dx, dy, 1);
    return [-dx / len, dy / len, 1 / len].map(v => Math.round((v * 0.5 + 0.5) * 255)) as [number, number, number];
  }));
  writeFileSync(`${out}/${name}-mr.png`, img(i => [0, Math.round(Math.min(1, Math.max(0, rough(i))) * 255), 0]));
  const near = blur(h, 4);
  let deepest = 1e-9;
  for (let i = 0; i < N * N; i++) deepest = Math.max(deepest, near[i]! - h[i]!);
  writeFileSync(`${out}/${name}-ao.png`, img(i => {
    const v = Math.round((1 - (Math.max(0, near[i]! - h[i]!) / deepest) * 0.8) * 255);
    return [v, v, v];
  }));
}

function asphalt(out: string): void {
  // Chippings rolled into the binder: small, flat-topped, mostly buried.
  const s = stones(96, [1.8, 3.0], 4, 0.25, 0.9, 1.6, 0.15, 0, 7);
  const binder = fbm(4, 4, 11), grain = fbm(64, 2, 13), drift = fbm(2, 2, 17);
  const h = s.height.map((v, i) => v * 0.6 + grain[i]! * 0.15);
  save(out, "asphalt", i => {
    const base = 0.045 + 0.01 * binder[i]!;
    const stone = 0.11 + 0.035 * s.tone[i]!;
    const e = s.exposed[i]!;
    const l = (base * (1 - e) + stone * e) * (1 + 0.15 * drift[i]!);
    return [l, l * 0.99, l * 1.02];
  }, h, i => 0.88 + 0.06 * Math.max(-1, Math.min(1, binder[i]!)) - 0.12 * s.exposed[i]!, 0.9);
}

function gravel(out: string): void {
  // Crushed stone 10 to 15 texels across in a dusty bed.
  const s = stones(40, [5, 8.5], 4, 0.55, 1.3, 1.4, 0.7, 0.07, 23);
  const dust = fbm(4, 4, 29);
  const warm = [0.33, 0.27, 0.2], grey = [0.22, 0.215, 0.21], soil = [0.15, 0.115, 0.08];
  save(out, "gravel", i => {
    const t = s.tone[i]! * 0.5 + 0.5, e = s.exposed[i]!;
    // Lighter on the stones' tops (weathered, dust-free), not shaded.
    const lift = 0.8 + 0.3 * Math.min(1, s.height[i]! / 8.5);
    return [0, 1, 2].map(k => {
      const stone = (warm[k]! * (1 - t) + grey[k]! * t) * lift;
      const bed = soil[k]! * (1 + 0.2 * dust[i]!);
      return stone * e + bed * (1 - e);
    }) as [number, number, number];
  }, s.height, i => 0.93 + 0.04 * Math.max(-1, Math.min(1, dust[i]!)) - 0.05 * s.exposed[i]!, 0.6);
}

const out = process.argv[2];
if (!out) throw new Error("usage: bun scripts/road-textures.ts <out-dir>");
asphalt(out);
gravel(out);
