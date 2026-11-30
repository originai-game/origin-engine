// Tileable road textures: asphalt and gravel, and a bridge's oak planks
// and ashlar, and a cliff's scree, albedo/normal/mr/ao PNGs.
//
// Run from the repository root, naming the textures to make (default all):
// bun scripts/road-textures.ts tests/fixtures/settlement-slope/assets/textures asphalt gravel
// bun scripts/road-textures.ts tests/fixtures/terrain-stream/assets/textures planks ashlar scree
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

/**
 * Courses of blocks a tile across: `courses` rows, each its own height
 * share and `blocks` blocks long on a staggered bond, cut by joints
 * `joint` texels wide. Each texel's block (a seed-stable index), its
 * distance in texels to the nearest joint, and its place in its block
 * (0..1 along and across).
 */
function courses(rows: number, blocks: number, joint: number, seed: number): { id: Int32Array; edge: Float64Array; along: Float64Array; across: Float64Array } {
  const r = rng(seed);
  // Row heights vary a little and sum to the tile.
  const share = Array.from({ length: rows }, () => 0.8 + 0.4 * r());
  const total = share.reduce((a, b) => a + b, 0);
  const tops = [0];
  for (const s of share) tops.push(tops[tops.length - 1]! + (s / total) * N);
  // Each row's joints: evenly spaced with a jitter, the row's offset half a
  // block from the last (a running bond).
  const ends = share.map((_, j) => {
    const offset = ((j % 2) * 0.5 + (r() - 0.5) * 0.2) * (N / blocks);
    return Array.from({ length: blocks }, (_, k) => (((offset + (k + (r() - 0.5) * 0.3) * (N / blocks)) % N) + N) % N).sort((a, b) => a - b);
  });
  const id = new Int32Array(N * N), edge = new Float64Array(N * N), along = new Float64Array(N * N), across = new Float64Array(N * N);
  for (let y = 0; y < N; y++) {
    let j = 0;
    while (y >= tops[j + 1]!) j++;
    const y0 = tops[j]!, y1 = tops[j + 1]!;
    const row = ends[j]!;
    for (let x = 0; x < N; x++) {
      // The joint at or left of x, wrapping the tile.
      let k = row.length - 1;
      for (let q = 0; q < row.length; q++) if (row[q]! <= x) k = q;
      const left = row[k]! <= x ? row[k]! : row[k]! - N;
      const right = k + 1 < row.length && row[k]! <= x ? row[k + 1]! : row[0]! + (row[0]! > x ? 0 : N);
      const i = y * N + x;
      id[i] = j * blocks + k;
      edge[i] = Math.min(x - left, right - x, y - y0, y1 - y) - joint / 2;
      along[i] = (x - left) / (right - left);
      across[i] = (y - y0) / (y1 - y0);
    }
  }
  return { id, edge, along, across };
}

/** A tile's rows as its columns. */
function transpose(a: Float64Array): Float64Array {
  const out = new Float64Array(N * N);
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) out[x * N + y] = a[y * N + x]!;
  return out;
}

function planks(out: string): void {
  // Oak deck boards across the road (image x), ten a tile, each half a
  // tile long, the butt joints staggered row to row, its grain run along it with
  // knots, its edges arrised into a dark gap, nail pairs over each
  // bearer.
  const b = courses(10, 2, 3, 41);
  const grainFine = fbm(64, 3, 43), streak = fbm(8, 3, 47), warp = fbm(4, 3, 53);
  const r = rng(59);
  const tone = Array.from({ length: 64 }, () => r() * 2 - 1);
  const knots: [number, number, number][] = Array.from({ length: 9 }, () => [r() * N, r() * N, 4 + 6 * r()]);
  const h = new Float64Array(N * N), lum = new Float64Array(N * N);
  for (let y = 0; y < N; y++) {
    for (let x = 0; x < N; x++) {
      const i = y * N + x;
      const e = b.edge[i]!;
      // The grain: thin lines along the board, wavy by a low-frequency warp.
      const line = Math.sin((y + warp[i]! * 18) * 1.9 + tone[b.id[i]! % 64]! * 7);
      let knot = 0;
      for (const [kx, ky, kr] of knots) {
        const dx = ((x - kx + N * 1.5) % N) - N / 2, dy = ((y - ky + N * 1.5) % N) - N / 2;
        knot = Math.max(knot, Math.exp(-(dx * dx * 0.15 + dy * dy) / (kr * kr)));
      }
      // Each board a little cupped and worn in the middle of its run.
      const cup = 0.6 * Math.sin(Math.PI * b.across[i]!);
      const nail = [0.12, 0.88].some(a => Math.hypot((b.along[i]! - a) * (N / 2), (b.across[i]! - 0.5) * (N / 10) * 0.9) < 2.2) ? 1 : 0;
      h[i] = e < 0 ? -2 : Math.min(2, e) + cup + line * 0.12 + grainFine[i]! * 0.15 - knot * 0.4 - nail * 0.5;
      lum[i] = e < 0 ? -1 : tone[b.id[i]! % 64]! * 0.3 + line * 0.1 + streak[i]! * 0.3 - knot * 0.45 - nail * 0.6 - Math.max(0, 1.5 - e) * 0.25;
    }
  }
  const oak = [0.2, 0.14, 0.09], gap = [0.02, 0.017, 0.014];
  save(out, "planks", i => {
    if (lum[i]! <= -1) return gap as [number, number, number];
    const l = 1 + lum[i]!;
    // Weathered oak greys toward the boards' worn tops.
    return oak.map((c, k) => c * l * (k === 2 ? 1.05 : 1)) as [number, number, number];
  }, h, i => (lum[i]! <= -1 ? 0.95 : 0.78 - 0.08 * Math.max(0, h[i]!) / 2.6), 1.2);
}

function ashlar(out: string): void {
  // Dressed limestone: five courses a tile with two or three blocks each,
  // lime joints set back, each block's face tooled and its arrises worn.
  // The courses run down the image (v, along a road), so a parapet's
  // courses follow the road on its sides and top.
  const b = courses(5, 3, 6, 61);
  const tool = fbm(48, 3, 67), patch = fbm(6, 4, 71), lichen = fbm(16, 3, 73);
  const r = rng(79);
  const tone = Array.from({ length: 64 }, () => r() * 2 - 1);
  const hRows = new Float64Array(N * N), toneRows = new Float64Array(N * N), joint = new Float64Array(N * N);
  for (let i = 0; i < N * N; i++) {
    const e = b.edge[i]!;
    // A block's face rises out of the mortar over its worn arris, its
    // middle a little proud and tooled.
    const face = Math.min(1, Math.max(0, e / 7));
    hRows[i] = e < 0 ? -1.5 : face * face * (3 - 2 * face) * 3 + 0.5 * Math.sin(Math.PI * b.across[i]!) * Math.sin(Math.PI * b.along[i]!) + tool[i]! * 0.5;
    toneRows[i] = tone[b.id[i]! % 64]!;
    joint[i] = e < 0 ? 1 : Math.max(0, 1 - e / 2);
  }
  const h = transpose(hRows), t = transpose(toneRows), jt = transpose(joint);
  const stone = [0.42, 0.39, 0.34], mortar = [0.2, 0.19, 0.17], moss = [0.22, 0.23, 0.13];
  save(out, "ashlar", i => {
    const l = 1 + t[i]! * 0.16 + patch[i]! * 0.22 - Math.max(0, 1 - h[i]! / 3) * 0.12;
    const green = Math.min(0.6, Math.max(0, lichen[i]! - 0.4) * 2);
    return [0, 1, 2].map(k => {
      const s = (stone[k]! * l) * (1 - green) + moss[k]! * green;
      return s * (1 - jt[i]!) + mortar[k]! * jt[i]!;
    }) as [number, number, number];
  }, h, i => 0.86 + 0.06 * jt[i]! + 0.04 * patch[i]!, 0.8);
}

function scree(out: string): void {
  // Talus under a cliff: angular clasts of the cliff's grey limestone, a
  // few a hand across among many smaller, lying in rock dust and grit, the
  // larger ones lit on their tops and the fines between them darker.
  const big = stones(9, [12, 22], 5, 0.6, 1.5, 2.5, 2, 0.12, 83);
  const small = stones(30, [4, 8], 4, 0.6, 1.4, 1.2, 0.8, 0.1, 89);
  const dust = fbm(4, 4, 97), grit = fbm(96, 2, 101);
  const h = new Float64Array(N * N);
  for (let i = 0; i < N * N; i++) h[i] = Math.max(big.height[i]!, small.height[i]! * 0.8) + grit[i]! * 0.3;
  const pale = [0.5, 0.48, 0.45], dark = [0.3, 0.29, 0.27], fines = [0.24, 0.22, 0.19];
  save(out, "scree", i => {
    const onBig = big.height[i]! >= small.height[i]! * 0.8;
    const t = (onBig ? big.tone[i]! : small.tone[i]!) * 0.5 + 0.5;
    const e = Math.max(big.exposed[i]!, small.exposed[i]!);
    const lift = 0.85 + 0.25 * Math.min(1, h[i]! / 18);
    return [0, 1, 2].map(k => {
      const stone = (pale[k]! * t + dark[k]! * (1 - t)) * lift;
      const bed = fines[k]! * (1 + 0.25 * dust[i]! + 0.1 * grit[i]!);
      return stone * e + bed * (1 - e);
    }) as [number, number, number];
  }, h, i => 0.9 + 0.05 * Math.max(-1, Math.min(1, dust[i]!)), 0.9);
}

const [out, ...names] = process.argv.slice(2);
if (!out) throw new Error("usage: bun scripts/road-textures.ts <out-dir> [asphalt|gravel|planks|ashlar|scree ...]");
const all: Record<string, (out: string) => void> = { asphalt, gravel, planks, ashlar, scree };
for (const name of names.length ? names : Object.keys(all)) {
  const make = all[name];
  if (!make) throw new Error(`no texture \`${name}\` (${Object.keys(all).join(", ")})`);
  make(out);
}
