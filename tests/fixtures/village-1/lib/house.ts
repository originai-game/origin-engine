import { type Mesh, type Tone, type V3, euler, meshes, rng } from "./mesh.ts";
import { noise } from "./land.ts";

// A mountain farmhouse, from its numbers: a plinth of field stones, walls of
// rammed earth or planks between posts, a gallery or a porch along the front, a
// roof of grey tiles laid course on course, and what its people hung and stacked
// under the eaves. The front wall stands on z = 0 and looks along +Z, the ground is y = 0.

export interface House {
  seed: number; w: number; d: number;
  /** The storeys' heights, and what each is walled with. */
  storeys: { h: number; wall: "earth" | "plank" }[];
  /** How far a gallery stands out from the upper storey; 0: none. */
  gallery: number;
  /** How deep a porch with posts runs along the front; 0: none. */
  porch: number;
  plinth: number;
  /** Rise of the roof per metre. */
  pitch: number;
  corn: number; chillies: number; wood: boolean; lanterns: boolean; lit: number;
}

type M = ReturnType<typeof meshes>;
interface Hole { x: number; y: number; w: number; h: number; kind: "door" | "window" | "slit" }

const grey = (r: () => number, a: number, b: number): number => a + (b - a) * r();

/** A wall's frame: `at(x, y, out)` in the house, x along the wall seen from outside, out from its outer face. */
interface Side { length: number; at: (x: number, y: number, out: number) => V3; yaw: number }

function cut(m: Mesh, side: Side, y0: number, y1: number, thick: number, holes: Hole[], tone: () => Tone) {
  const xs = [...new Set([-side.length / 2, side.length / 2, ...holes.flatMap((h) => [h.x - h.w / 2, h.x + h.w / 2])])].sort((a, b) => a - b);
  const q = euler(0, side.yaw, 0);
  for (let i = 0; i + 1 < xs.length; i++) {
    const a = xs[i]!, b = xs[i + 1]!, mid = (a + b) / 2, own = holes.filter((h) => Math.abs(mid - h.x) < h.w / 2).sort((p, r) => p.y - r.y);
    let y = y0;
    const put = (lo: number, hi: number) => { if (hi - lo > 0.01) m.box(side.at(mid, (lo + hi) / 2, -thick / 2), [b - a, hi - lo, thick], tone(), q); };
    for (const h of own) { put(y, h.y); y = h.y + h.h; }
    put(y, y1);
  }
}

function opening(M: M, side: Side, h: Hole, thick: number, r: () => number, lit: boolean) {
  const wood = M.of("timber"), dark = M.of("dark"), q = euler(0, side.yaw, 0), t = grey(r, 0.55, 0.8);
  const bar = (x: number, y: number, w: number, hh: number, out: number, d: number, tone: Tone = t) => wood.box(side.at(x, y, out), [w, hh, d], tone, q);
  const f = 0.09, in_ = -Math.min(0.16, thick * 0.5), mid = h.y + h.h / 2;
  // Frame, lintel and sill.
  bar(h.x - h.w / 2 + f / 2, mid, f, h.h, in_, 0.12); bar(h.x + h.w / 2 - f / 2, mid, f, h.h, in_, 0.12);
  bar(h.x, h.y + h.h - f / 2, h.w, f, in_, 0.12);
  bar(h.x, h.y + h.h + 0.08, h.w + 0.5, 0.16, -thick / 2 + 0.015, thick + 0.03, t * 0.85);
  if (h.kind === "door") {
    bar(h.x, h.y + 0.07, h.w, 0.14, in_, 0.16, t * 0.9);
    const leaf = (h.w - 2 * f) / 2, ajar = r() < 0.5 ? 0.5 + r() * 0.6 : 0;
    dark.box(side.at(h.x, mid, in_ - 0.5), [h.w + 0.6, h.h + 0.2, 0.05], 1, q);
    for (const s of [-1, 1]) {
      const a = s === 1 ? ajar : 0, px = h.x + s * (h.w / 2 - f), boards = 4;
      for (let i = 0; i < boards; i++) {
        const o = (i + 0.5) * leaf / boards, x = px - s * o * Math.cos(a), out = in_ - 0.05 - o * Math.sin(a);
        wood.box(side.at(x, h.y + 0.14 + (h.h - f - 0.14) / 2, out), [leaf / boards - 0.006, h.h - f - 0.16, 0.045], t * grey(r, 0.8, 1.05), euler(0, side.yaw + s * a, 0));
      }
    }
    return;
  }
  bar(h.x, h.y + f / 2, h.w, f, in_, 0.12);
  bar(h.x, h.y - 0.03, h.w + 0.16, 0.06, 0.02, 0.16, t * 0.9);
  // Paper behind the lattice, a lamp behind some of it.
  M.of(lit ? "lamplight" : "paper").box(side.at(h.x, mid, in_ - 0.05), [h.w - 0.08, h.h - 0.08, 0.015], grey(r, 0.8, 1), q);
  dark.box(side.at(h.x, mid, in_ - 0.1), [h.w, h.h, 0.02], 1, q);
  if (h.kind === "slit") { for (let i = 1; i < 4; i++) bar(h.x - h.w / 2 + h.w * i / 4, mid, 0.035, h.h, in_, 0.05); return; }
  const n = Math.round(h.w / 0.13), k = Math.round(h.h / 0.13);
  for (let i = 1; i < n; i++) bar(h.x - h.w / 2 + h.w * i / n, mid, i * 2 === n ? 0.07 : 0.022, h.h - f, in_, i * 2 === n ? 0.07 : 0.03);
  for (let i = 1; i < k; i++) if (i % 3 !== 2 || k < 5) bar(h.x, h.y + h.h * i / k, h.w - f, 0.022, in_, 0.03);
}

/** Tiles over a slope: x along the eave, v up the slope; troughs and covers, each course lapping the one below. */
function tiles(m: Mesh, x0: number, x1: number, eave: (x: number) => V3, up: V3, out: V3, length: number, r: () => number, seed: number) {
  const pitch = 0.235, course = 0.215, rows = Math.round((x1 - x0) / pitch), courses = Math.round(length / course), step = length / courses;
  const shape: [number, number, number][] = [[0, 0.004, 0], [0.2, 0.024, 0.45], [0.27, 0.062, 0.8], [0.38, 0.09, 0.4], [0.5, 0.1, 0], [0.62, 0.09, -0.4], [0.73, 0.062, -0.8], [0.8, 0.024, -0.45], [1, 0.004, 0]];
  const w = (x1 - x0) / rows;
  for (let i = 0; i < rows; i++) {
    const row = grey(r, -0.012, 0.012), rise = grey(r, -0.006, 0.006);
    for (let j = 0; j < courses; j++) {
      const age = noise((x0 + i * w) / 1.3 + seed, j * step / 1.1), damp = 1 - j / courses;
      let g = grey(r, 0.62, 1.08) + 0.2 * age; if (r() < 0.05) g *= 1.45; if (r() < 0.05) g *= 0.6;
      const moss = Math.max(0, noise((x0 + i * w) / 0.9 + 9, j * step / 0.8 + seed) + 0.5 * damp - 0.42) * 1.3;
      const tone: Tone = [g * (1 - 0.25 * moss), g * (1 + 0.12 * moss), g * (1 - 0.5 * moss)];
      const slip = grey(r, -0.012, 0.012), lift = rise + grey(r, -0.004, 0.005);
      const point = (k: number, v: number, high: number): V3 => {
        const [u, h] = shape[k]!, x = x0 + (i + u) * w + row, e = eave(x), y = h + high + lift;
        return [e[0] + up[0] * v + out[0] * y, e[1] + up[1] * v + out[1] * y, e[2] + up[2] * v + out[2] * y];
      };
      const v0 = Math.max(0, j * step - 0.02 + slip), v1 = (j + 1) * step + 0.01, lo: number[] = [], hi: number[] = [];
      for (let k = 0; k < shape.length; k++) {
        const s = shape[k]![2], n: V3 = [out[0] - s, out[1], out[2]], l = Math.hypot(...n), nn: V3 = [n[0] / l, n[1] / l, n[2] / l];
        lo.push(m.vertex(point(k, v0, 0.026), nn, tone)); hi.push(m.vertex(point(k, v1, 0), nn, tone));
      }
      const mirrored = up[2] > 0;
      for (let k = 0; k + 1 < shape.length; k++) {
        const a = lo[k]!, b = lo[k + 1]!, c = hi[k + 1]!, d = hi[k]!;
        if (mirrored) m.indices.push(a, c, b, a, d, c); else m.indices.push(a, b, c, a, c, d);
      }
      // The lower edge of the cover, dark under it.
      const front: V3 = [-up[0], -up[1], -up[2]], t2: Tone = [g * 0.7, g * 0.7, g * 0.7];
      for (let k = 1; k + 2 < shape.length; k++) {
        const low = (q: number): V3 => { const p = point(q, v0, j ? 0 : 0.002), drop = j ? 0 : 0.0; return [p[0] - out[0] * drop, p[1] - out[1] * drop, p[2] - out[2] * drop]; };
        m.face([low(k), low(k + 1), point(k + 1, v0, 0.026), point(k, v0, 0.026)], front, t2);
      }
    }
  }
}

function plinth(m: Mesh, h: House, zf: number, r: () => number) {
  // Field stones in courses, no two of a size, standing a little out of the core.
  const x = h.w / 2 + 0.12, back = -h.d - 0.12, top = h.plinth, deep = -0.4;
  m.box([0, (top - 0.06 + deep) / 2, (zf + back) / 2], [2 * x - 0.14, top - 0.06 - deep, zf - back - 0.14], 0.45);
  const run = (length: number, at: (s: number, y: number) => V3, yaw: number) => {
    let y = deep;
    while (y < top - 0.02) {
      const c = Math.min(top - y, grey(r, 0.16, 0.27)); let s = 0;
      while (s < length) {
        const l = Math.min(length - s + 0.03, grey(r, 0.22, 0.52)), p = at(s + l / 2, y + c / 2);
        const t = grey(r, 0.65, 1.15), k = grey(r, -0.05, 0.05);
        m.stone([p[0], p[1], p[2]], [l * 0.51, c * 0.52, 0.15 + 0.05 * r()], [t * (1 + k), t, t * (1 - k)], euler(grey(r, -0.12, 0.12), yaw, grey(r, -0.08, 0.08)), r);
        s += l;
      }
      y += c;
    }
  };
  run(2 * x, (s, y) => [-x + s, y, zf - 0.1], 0); run(2 * x, (s, y) => [-x + s, y, back + 0.1], 0);
  run(zf - back, (s, y) => [-x + 0.1, y, back + s], Math.PI / 2); run(zf - back, (s, y) => [x - 0.1, y, back + s], Math.PI / 2);
  // Flags over it.
  let s = -x;
  while (s < x) { const l = Math.min(x - s, grey(r, 0.5, 1)); m.box([s + l / 2, top - 0.03, zf - 0.22], [l - 0.012, 0.1, 0.5], grey(r, 0.85, 1.15)); s += l; }
}

/** Where the chimney's mouth is, in the house's own frame. */
export const chimney = (h: House): V3 => {
  const eaves = h.plinth + h.storeys.reduce((a, s) => a + s.h, 0), f = front(h);
  return [h.w * 0.3, eaves + (f.zf - f.zb) / 2 * h.pitch + 0.45, (f.zf + f.zb) / 2 - 1.1];
};
/** The underside of the roof over a place z. */
const under = (h: House, z: number) => {
  const eaves = h.plinth + h.storeys.reduce((a, s) => a + s.h, 0), { zf, zb } = front(h), mid = (zf + zb) / 2;
  return eaves + 0.02 + (Math.max(-mid, h.d + mid) - Math.abs(z - mid)) * h.pitch;
};
const front = (h: House) => ({ zf: Math.max(h.gallery + 0.55, h.porch + 0.5, 0.95), zb: -h.d - 0.75 });

export function house(h: House) {
  const r = rng(h.seed), M = meshes(), wood = M.of("timber"), base = h.plinth, porchZ = Math.max(h.porch, 0.5);
  plinth(M.of("stone"), h, porchZ + 0.12, r);
  M.of("stone").box([0, base - 0.05, porchZ / 2], [h.w, 0.08, porchZ], 0.8);
  const sides: Side[] = [
    { length: h.w, yaw: 0, at: (x, y, o) => [x, y, o] },
    { length: h.w, yaw: Math.PI, at: (x, y, o) => [-x, y, -h.d - o] },
    { length: h.d, yaw: Math.PI / 2, at: (x, y, o) => [h.w / 2 + o, y, -h.d / 2 - x] },
    { length: h.d, yaw: -Math.PI / 2, at: (x, y, o) => [-h.w / 2 - o, y, -h.d / 2 + x] },
  ];
  const bay = h.w / 3; let y = base;
  h.storeys.forEach((s, level) => {
    sides.forEach((side, i) => {
      const holes: Hole[] = i === 0
        ? level === 0
          ? [{ x: 0, y, w: 1.55, h: 2.25, kind: "door" }, ...[-1, 1].map((k) => ({ x: k * bay, y: y + 0.95, w: 1.3, h: 1.15, kind: "window" as const }))]
          : [-1, 0, 1].map((k) => (h.gallery && k === 0 ? { x: 0, y, w: 1.4, h: 2, kind: "door" as const } : { x: k * bay, y: y + 0.85, w: s.wall === "earth" ? 0.85 : 1.4, h: s.wall === "earth" ? 0.9 : 1.1, kind: "window" as const }))
        : i === 1 ? [-1, 1].map((k) => ({ x: k * bay, y: y + 1.4, w: 0.6, h: 0.6, kind: "slit" as const }))
          : [{ x: 0.9, y: y + (level ? 0.95 : 1.35), w: 0.65, h: 0.7, kind: "slit" }];
      const thick = s.wall === "earth" ? 0.42 : 0.1;
      if (s.wall === "earth") cut(M.of("earth"), side, y, y + s.h, thick, holes, () => 1);
      else {
        // Upright planks between posts, a beam below and above.
        const n = Math.round(side.length / 0.2), wpl = side.length / n, q = euler(0, side.yaw, 0);
        for (let k = 0; k < n; k++) {
          const x = -side.length / 2 + (k + 0.5) * wpl, own = holes.filter((o) => Math.abs(o.x - x) < o.w / 2 + wpl * 0.3), t = grey(r, 0.7, 1.12);
          let at = y; const put = (a: number, b: number) => { if (b - a > 0.02) wood.box(side.at(x, (a + b) / 2, -0.05 + grey(r, -0.006, 0.006)), [wpl - 0.007, b - a, 0.035], [t, t * grey(r, 0.96, 1), t * grey(r, 0.9, 1)], q); };
          for (const o of own.sort((a, b) => a.y - b.y)) { put(at, o.y); at = o.y + o.h; }
          put(at, y + s.h);
        }
        const posts = i < 2 ? [-1.5, -0.5, 0.5, 1.5].map((k) => k * bay) : [-0.5, 0, 0.5].map((k) => k * side.length);
        for (const x of posts) wood.rod(side.at(x, y - 0.02, 0), side.at(x, y + s.h, 0), 0.12, 0.11, 10, grey(r, 0.62, 0.8));
        for (const yy of [y + 0.09, y + s.h - 0.12]) wood.box(side.at(0, yy, 0), [side.length, 0.18, 0.12], grey(r, 0.65, 0.8), q);
      }
      for (const o of holes) opening(M, side, o, thick, r, o.kind === "window" && r() < h.lit);
      M.of("dark").box(side.at(0, y + s.h / 2, -Math.max(0.75, thick + 0.35)), [side.length - 1.4, s.h, 0.03], 1, euler(0, side.yaw, 0));
    });
    y += s.h;
    if (level + 1 < h.storeys.length) {
      // Floor beams' ends in the wall, and the gallery they carry.
      const g = h.gallery || 0.16;
      for (let k = 0; k <= 8; k++) wood.box([-h.w / 2 + 0.1 + k * (h.w - 0.2) / 8, y - 0.12, g / 2 - 0.1], [0.13, 0.17, g + 0.2], grey(r, 0.6, 0.85));
      if (h.gallery) gallery(M, h, y, r);
    }
  });
  roof(M, h, y, r);
  const pt = under(h, h.porch - 0.12) - 0.05;
  if (h.porch) for (const k of [-1.5, -0.5, 0.5, 1.5]) {
    const x = k * bay * 0.985, z = h.porch - 0.12;
    M.of("stone").rod([x, base, z], [x, base + 0.2, z], 0.2, 0.16, 10, 0.95);
    wood.rod([x, base + 0.2, z], [x, pt, z], 0.115, 0.1, 10, grey(r, 0.6, 0.78));
    wood.box([x, pt - 0.28, z / 2], [0.12, 0.2, z], 0.66);
  }
  if (h.porch) wood.box([0, pt - 0.12, h.porch - 0.12], [h.w + 0.3, 0.2, 0.13], 0.66);
  dressing(M, h, y, r);
  yard(M, h, r);
  // Steps up to the door.
  const n = Math.max(1, Math.round(base / 0.17));
  for (let i = 0; i < n; i++) M.of("stone").box([0, (n - i) * base / n / 2 - 0.35 - base / n / 2, porchZ + 0.36 + i * 0.32], [2.2, (n - i) * base / n + 0.7 - base / n, 0.36], grey(r, 0.85, 1.1));
  return M;
}

function gallery(M: M, h: House, y: number, r: () => number) {
  const wood = M.of("timber"), g = h.gallery, w = h.w - 0.1, n = Math.round(w / 0.17);
  for (let i = 0; i < 7; i++) wood.box([0, y + 0.015, 0.1 + (i + 0.5) * (g - 0.1) / 7], [w, 0.03, (g - 0.1) / 7 - 0.008], grey(r, 0.75, 1.1));
  wood.box([0, y - 0.05, g], [w + 0.1, 0.2, 0.07], 0.75);
  const top = Math.min(h.storeys[1]!.h, under(h, g) - y - 0.04);
  for (const k of [-1.5, -0.5, 0.5, 1.5]) wood.box([k * w / 3, y + top / 2 - 0.1, g - 0.02], [0.12, top + 0.2, 0.12], grey(r, 0.62, 0.78));
  wood.box([0, y + 0.95, g - 0.02], [w, 0.07, 0.1], 0.8); wood.box([0, y + 0.16, g - 0.02], [w, 0.05, 0.06], 0.75);
  wood.box([0, y + top - 0.05, g - 0.02], [w + 0.3, 0.16, 0.12], 0.68);
  for (let i = 1; i < n; i++) wood.box([-w / 2 + i * w / n, y + 0.55, g - 0.02], [0.034, 0.76, 0.034], grey(r, 0.7, 1));
  for (const s of [-1, 1]) { wood.box([s * w / 2, y + 0.95, g / 2], [0.08, 0.07, g], 0.8); for (let i = 1; i < 6; i++) wood.box([s * w / 2, y + 0.5, i * g / 6], [0.034, 0.86, 0.034], grey(r, 0.7, 1)); }
}

function roof(M: M, h: House, eaves: number, r: () => number) {
  const wood = M.of("timber"), tile = M.of("tile"), { zf, zb } = front(h), half = (zf - zb) / 2, mid = (zf + zb) / 2;
  const over = 0.75, x0 = -h.w / 2 - over, x1 = h.w / 2 + over, slope = Math.atan(h.pitch), length = half / Math.cos(slope);
  // The walls' tops meet the slopes: the eaves hang below them as far as they stand out.
  const low = eaves - (half - Math.max(-mid, h.d + mid)) * h.pitch + 0.16, ridge = low + half * h.pitch;
  const sag = (x: number) => -0.07 * Math.cos(x / (h.w / 2 + over) * Math.PI / 2) + 0.05 * Math.pow(Math.abs(x) / (h.w / 2 + over), 4);
  for (const s of [1, -1]) {
    const up: V3 = [0, Math.sin(slope), -s * Math.cos(slope)], out: V3 = [0, Math.cos(slope), s * Math.sin(slope)];
    tiles(tile, x0, x1, (x) => [x, low + sag(x) + 0.05, mid + s * half], up, out, length, r, h.seed + s);
    // Boards and rafters under them.
    const q = euler(s * slope, 0, 0), c: V3 = [0, (low + ridge) / 2 - 0.035, mid + s * half / 2];
    wood.box(c, [x1 - x0 - 0.06, 0.03, length], 0.55, q);
    for (let x = x0 + 0.1; x < x1; x += 0.42) wood.box([x, c[1] - 0.065, c[2]], [0.075, 0.09, length - 0.02], grey(r, 0.6, 0.95), q);
    wood.box([0, low - 0.02, mid + s * (half + 0.0)], [x1 - x0, 0.13, 0.03], 0.7);
    for (const e of [x0, x1]) wood.box([e, c[1] - 0.05, c[2]], [0.04, 0.24, length + 0.05], 0.72, q);
  }
  // Purlins' ends in the gables.
  for (const e of [-1, 1]) for (let k = -2; k <= 2; k++) { const z = mid + k * half * 0.36; wood.rod([e * (h.w / 2 - 0.1), ridge - Math.abs(k) * half * 0.36 * h.pitch - 0.24, z], [e * (h.w / 2 + over - 0.05), ridge - Math.abs(k) * half * 0.36 * h.pitch - 0.24, z], 0.085, 0.085, 8, 0.75); }
  // Gable walls up under the slopes.
  const top = h.storeys[h.storeys.length - 1]!.wall, zA = 0, zB = -h.d, under = (z: number) => ridge - Math.abs(z - mid) * h.pitch - 0.14;
  for (const e of [-1, 1]) {
    const x = e * h.w / 2;
    if (top === "earth") {
      const m = M.of("earth"), ring: [number, number][] = [[zA, eaves - 0.02], [zA, under(zA)], [mid, under(mid)], [zB, under(zB)], [zB, eaves - 0.02]];
      m.face(ring.map(([z, y]) => [x, y, z] as V3), [e, 0, 0], 1); m.face(ring.map(([z, y]) => [x - e * 0.42, y, z] as V3), [-e, 0, 0], 1);
    } else {
      const n = Math.round(h.d / 0.2);
      for (let i = 0; i < n; i++) { const z = zB + (i + 0.5) * h.d / n, t = grey(r, 0.7, 1.1), y1 = under(z); if (y1 > eaves) wood.box([x - e * 0.05, (eaves + y1) / 2, z], [0.035, y1 - eaves, h.d / n - 0.007], t); }
      wood.rod([x, eaves, mid], [x, under(mid), mid], 0.1, 0.1, 8, 0.7);
      wood.box([x, eaves + 0.05, mid], [0.12, 0.16, h.d * 0.98], 0.68);
    }
  }
  // Front and back walls up to the slopes.
  for (const z of [zA, zB]) { const y1 = under(z); if (y1 > eaves + 0.02) M.of(top === "earth" ? "earth" : "timber").box([0, (eaves + y1) / 2 - 0.01, z + (z === zA ? -0.12 : 0.12)], [h.w - 0.02, y1 - eaves + 0.02, 0.2], top === "earth" ? 1 : 0.75); }
  // The ridge: a bed of tiles, tiles stood on edge along it, swept up at its ends.
  const steps = 46, X = (i: number) => x0 - 0.05 + (x1 - x0 + 0.1) * i / steps;
  const lift = (x: number) => sag(x) + 0.2 * Math.pow(Math.abs(x) / (h.w / 2 + over), 8);
  for (let i = 0; i < steps; i++) { const a = X(i), b = X(i + 1), y = ridge + 0.14, da = lift(a), db = lift(b); tile.box([(a + b) / 2, y + (da + db) / 2, mid], [b - a + 0.01, 0.13, 0.27], grey(r, 0.7, 1), euler(0, 0, Math.atan2(db - da, b - a))); }
  for (let x = x0; x < x1; x += 0.055) if (Math.abs(x) > 0.28) tile.box([x, ridge + 0.27 + lift(x), mid], [0.018, 0.17, 0.2], grey(r, 0.6, 1.15), euler(0, 0, x < 0 ? 0.42 : -0.42));
  for (let k = -2; k <= 2; k++) tile.box([k * 0.09, ridge + 0.3 + sag(0), mid], [0.02, 0.26 - Math.abs(k) * 0.04, 0.2], 0.95, euler(0, 0, -k * 0.3));
  // The chimney.
  const [cx, cy, cz] = chimney(h), brick = M.of("stone");
  brick.box([cx, cy - 0.75, cz], [0.55, 1.4, 0.5], 0.75); brick.box([cx, cy - 0.06, cz], [0.68, 0.09, 0.62], 0.6);
  for (const s of [-1, 1]) brick.box([cx + s * 0.24, cy + 0.06, cz], [0.1, 0.18, 0.5], 0.5);
  tile.box([cx, cy + 0.18, cz], [0.74, 0.05, 0.66], 0.8);
}

function dressing(M: M, h: House, eaves: number, r: () => number) {
  const wood = M.of("timber"), base = h.plinth, bay = h.w / 3, lineZ = h.gallery ? h.gallery + 0.09 : h.porch ? h.porch - 0.02 : 0.1, lineY = under(h, lineZ) - 0.22;
  // Red paper pasted at the door, faded by a year of sun.
  const paper = M.of("couplet"), sheet = (x: number, y: number, w: number, hh: number, z: number, uv: [number, number][]) => paper.face([[x - w / 2, y - hh / 2, z], [x + w / 2, y - hh / 2, z], [x + w / 2, y + hh / 2, z], [x - w / 2, y + hh / 2, z]], [0, 0, 1], grey(r, 0.85, 1.05), uv);
  sheet(1.03, base + 1.35, 0.25, 1.6, 0.012, [[0.005, 0.995], [0.29, 0.995], [0.29, 0.005], [0.005, 0.005]]);
  sheet(-1.03, base + 1.35, 0.25, 1.6, 0.012, [[0.315, 0.995], [0.6, 0.995], [0.6, 0.005], [0.315, 0.005]]);
  sheet(0, base + 2.53, 1.2, 0.24, 0.036, [[0.98, 0.937], [0.98, 0.06], [0.63, 0.06], [0.63, 0.937]]);
  // Maize and peppers strung under the eaves.
  const corn = M.of("maize"), husk = M.of("husk"), hot = M.of("chilli");
  const spots: number[] = []; for (let i = 0; i < h.corn + h.chillies; i++) spots.push(-h.w / 2 + 0.7 + (i + 0.3 + 0.4 * r()) * (h.w - 1.4) / (h.corn + h.chillies));
  const red = new Set<number>(); while (red.size < h.chillies) red.add(Math.floor(r() * spots.length));
  spots.forEach((x, i) => {
    const long = red.has(i) ? 0.75 + r() * 0.5 : 0.8 + r() * 0.7;
    husk.rod([x, lineY + 0.1, lineZ], [x, lineY - long, lineZ], 0.008, 0.008, 4, 0.8);
    if (red.has(i)) for (let k = 0; k < long * 95; k++) { const a = r() * 6.28, y = lineY - 0.08 - r() * long, o = 0.03 + r() * 0.045; hot.lump([x + Math.cos(a) * o, y, lineZ + Math.sin(a) * o], [0.013, 0.05, 0.013], 5, 3, grey(r, 0.55, 1.2), euler(Math.sin(a) * 0.7, 0, -Math.cos(a) * 0.7)); }
    else for (let k = 0; k < long * 62; k++) {
      const a = k * 2.4, y = lineY - 0.1 - k / 62 + grey(r, -0.02, 0.02), o = grey(r, 0.045, 0.062); const t = grey(r, 0.75, 1.15);
      corn.lump([x + Math.cos(a) * o, y, lineZ + Math.sin(a) * o], [0.027, 0.095, 0.027], 7, 5, [t, t * grey(r, 0.85, 1.02), t * 0.9], euler(Math.sin(a) * grey(r, 0.2, 0.42), 0, -Math.cos(a) * grey(r, 0.2, 0.42)));
      if (k % 3 === 0) husk.lump([x + Math.cos(a) * 0.03, y + 0.09, lineZ + Math.sin(a) * 0.03], [0.03, 0.05, 0.03], 5, 3, grey(r, 0.7, 1.1));
    }
  });
  if (h.wood) {
    // Split logs stacked against the wall under a window.
    const x0 = -h.w / 2 + 0.35, n = 13, ends = M.of("log-end");
    for (let j = 0; j < 7; j++) for (let i = 0; i < n - (j % 2); i++) {
      const x = x0 + (i + (j % 2) / 2) * 0.155, y = base + 0.075 + j * 0.128, rr = grey(r, 0.055, 0.078), z = grey(r, 0.42, 0.5), t = grey(r, 0.5, 0.9);
      if (x > -bay * 0.55) continue;
      wood.rod([x, y, 0.04], [x, y, z], rr, rr, 11, t * 0.75);
      const spin = r() * 6.28, wedge = r() < 0.3 ? 6 : 11, rim = Array.from({ length: wedge }, (_, q) => q / 11 * Math.PI * 2);
      ends.face(rim.map((q) => [x + Math.cos(q + spin) * rr, y + Math.sin(q + spin) * rr, z + 0.004] as V3), [0, 0, 1], grey(r, 0.6, 1.1), rim.map((q) => [0.5 + 0.49 * Math.cos(q), 0.5 + 0.49 * Math.sin(q)]));
    }
  }
  if (h.lanterns) for (const s of [-1, 1]) {
    const x = s * bay * 0.62, y = lineY - 0.55; wood.rod([x, lineY + 0.1, lineZ], [x, y + 0.2, lineZ], 0.006, 0.006, 4, 0.4);
    M.of("lantern").lump([x, y, lineZ], [0.2, 0.17, 0.2], 14, 8, 1); M.of("husk").rod([x, y + 0.15, lineZ], [x, y + 0.2, lineZ], 0.09, 0.09, 12, [0.9, 0.7, 0.2]); M.of("husk").rod([x, y - 0.2, lineZ], [x, y - 0.15, lineZ], 0.09, 0.09, 12, [0.9, 0.7, 0.2]);
    M.of("red-paper").rod([x, y - 0.42, lineZ], [x, y - 0.2, lineZ], 0.035, 0.02, 7, 1);
  }
  // A long bench and a broom by the wall.
  const bx = bay * 1.05, bz = 0.62; wood.box([bx, base + 0.44, bz], [1.35, 0.05, 0.24], 1.05);
  for (const s of [-1, 1]) for (const q of [-1, 1]) wood.box([bx + s * 0.5, base + 0.21, bz + q * 0.08], [0.05, 0.43, 0.05], 0.9, euler(q * -0.12, 0, s * 0.1));
  wood.rod([bay * 0.52, base + 0.35, 0.3], [bay * 0.5, base + 1.35, 0.06], 0.013, 0.013, 6, 1.2); M.of("husk").rod([bay * 0.52, base + 0.02, 0.38], [bay * 0.52, base + 0.42, 0.28], 0.16, 0.03, 8, 0.6);
}

/** How far the levelled yard reaches before every house. */
export const YARD = 4.4;
/** The yard's front: a dry wall holding it up over the lane, open at its steps, flags to the door, and what stands about. */
function yard(M: M, h: House, r: () => number) {
  const stone = M.of("stone"), x = h.w / 2 + 0.9, gap = 1.05, z = YARD, deep = -1.7;
  const wall = (length: number, at: (s: number, y: number) => V3, yaw: number) => {
    let y = deep;
    while (y < 0.24) {
      const c = grey(r, 0.17, 0.3); let s = 0;
      while (s < length) { const l = Math.min(length - s + 0.05, grey(r, 0.28, 0.66)), p = at(s + l / 2, y + c / 2), t = grey(r, 0.5, 1.05), k = grey(r, -0.04, 0.07); stone.stone([p[0], p[1], p[2]], [l * 0.52, c * 0.54, 0.24 + 0.07 * r()], [t * (1 + k), t * (1 + k * 0.6), t * (1 - k)], euler(grey(r, -0.15, 0.15), yaw + grey(r, -0.08, 0.08), grey(r, -0.12, 0.12)), r); s += l; }
      y += c;
    }
  };
  wall(x - gap, (s, y) => [-x + s, y, z], 0); wall(x - gap, (s, y) => [gap + s, y, z], 0);
  wall(3.4, (s, y) => [-x, y, z - s], Math.PI / 2); wall(3.4, (s, y) => [x, y, z - s], Math.PI / 2);
  for (let i = 0; i < 8; i++) stone.box([grey(r, -0.03, 0.03), -0.1 - i * 0.17 - 0.6, z - 0.1 + i * 0.34], [2 * gap - 0.1, 1.42, 0.4], grey(r, 0.75, 1.05), euler(0.02, grey(r, -0.02, 0.02), 0));
  // Flags from the steps to the door.
  for (let v = h.porch || 0.6; v < z - 0.4; v += 0.62) for (let u = -1; u <= 1; u++) stone.box([u * 0.68 + grey(r, -0.05, 0.05), -0.02, v + 0.3 + grey(r, -0.04, 0.04)], [grey(r, 0.56, 0.66), 0.09, grey(r, 0.52, 0.6)], grey(r, 0.75, 1.1), euler(0, grey(r, -0.07, 0.07), 0));
  // Trays of peppers and maize drying on trestles.
  const wood = M.of("timber"), straw = M.of("straw");
  for (let k = 0; k < (h.chillies > 2 ? 3 : 2); k++) {
    const cx = h.w * 0.2 + k * 1.25, cz = z - 1.35 + grey(r, -0.12, 0.12), y = 0.78, hot = k % 2 === 0;
    for (const s of [-0.42, 0.42]) { wood.rod([cx + s, 0, cz - 0.4], [cx + s, y - 0.04, cz + 0.1], 0.022, 0.02, 6, 1); wood.rod([cx + s, 0, cz + 0.4], [cx + s, y - 0.04, cz - 0.1], 0.022, 0.02, 6, 1); wood.rod([cx + s, y - 0.05, cz - 0.55], [cx + s, y - 0.05, cz + 0.55], 0.02, 0.02, 6, 1.1); }
    straw.lathe([cx, y, cz], [[0, 0.02], [0, 0.5], [0.02, 0.56], [0.075, 0.6], [0.075, 0.57], [0.03, 0.53], [0.012, 0.5], [0.012, 0.01]], 26, grey(r, 0.8, 1.1));
    for (let i = 0; i < 230; i++) { const a = r() * 6.28, d = Math.sqrt(r()) * 0.5, p: V3 = [cx + Math.cos(a) * d, y + 0.022 + r() * 0.02, cz + Math.sin(a) * d]; if (hot) M.of("chilli").lump(p, [0.011, 0.042, 0.011], 4, 3, grey(r, 0.6, 1.3), euler(Math.PI / 2, r() * 6.28, 0)); else if (i < 90) M.of("maize").lump(p, [0.026, 0.09, 0.026], 6, 4, grey(r, 0.75, 1.15), euler(Math.PI / 2, r() * 6.28, 0)); }
  }
  // A water jar, a basket, a stool.
  const jx = -h.w / 2 + 0.5, jz = (h.porch || 0.5) + 0.75;
  M.of("clay").lathe([jx, 0, jz], [[0, 0.2], [0.08, 0.25], [0.2, 0.31], [0.34, 0.355], [0.48, 0.365], [0.6, 0.335], [0.68, 0.29], [0.72, 0.28], [0.74, 0.31], [0.765, 0.315], [0.77, 0.29], [0.72, 0.25], [0.5, 0.27]], 36, 1); M.of("dark").lathe([jx, 0.6, jz], [[0, 0.27], [0.001, 0.001]], 16, 1);
  M.of("dark").lathe([jx + 0.95, 0.005, jz + 0.1], [[0, 0.01], [0, 0.15], [0.34, 0.25], [0.345, 0.01]], 16, 1);
  for (let j = 0; j < 13; j++) for (let i = 0; i < 24; i++) { const a = (i + (j % 2) / 2) / 24 * 6.2832, R = 0.16 + 0.105 * j / 13; straw.box([jx + 0.95 + Math.cos(a) * R, (j + 0.5) * 0.028, jz + 0.1 + Math.sin(a) * R], [R * 0.272, 0.026, 0.008], grey(r, 0.5, 1.1), euler(0, Math.PI / 2 - a, 0)); }
  for (let i = 0; i < 24; i++) { const a = i / 24 * 6.2832, b = (i + 1) / 24 * 6.2832; straw.rod([jx + 0.95 + Math.cos(a) * 0.268, 0.37, jz + 0.1 + Math.sin(a) * 0.268], [jx + 0.95 + Math.cos(b) * 0.268, 0.37, jz + 0.1 + Math.sin(b) * 0.268], 0.013, 0.013, 6, 0.9); }
  for (let i = 0; i < 26; i++) { const a = r() * 6.28, d = Math.sqrt(r()) * 0.2; M.of("leaf").lump([jx + 0.95 + Math.cos(a) * d, 0.33 + r() * 0.1, jz + 0.1 + Math.sin(a) * d], [0.05 + r() * 0.05, 0.12, 0.02], 6, 4, grey(r, 0.7, 1.7), euler(r() * 2 - 1, r() * 6.28, r() * 2 - 1)); }
}
