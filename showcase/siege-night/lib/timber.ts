// Rough-hewn things built of limbs, sheets and boxes into one skin: stakes,
// arrows, tents, shields and the keep's trebuchets.
type P = readonly [number, number, number];
export interface Skin { positions: Float32Array; normals: Float32Array; uvs: Float32Array; indices: Uint32Array }

const sub = (a: P, b: P): P => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a: P, b: P): P => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a: P): P => { const l = Math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };

export class Timber {
  private readonly p: number[] = [];
  private readonly n: number[] = [];
  private readonly t: number[] = [];
  private readonly i: number[] = [];

  /** Three or four corners, counter-clockwise from the side they are seen from. */
  face(...c: readonly P[]): this {
    const n = unit(cross(sub(c[1]!, c[0]!), sub(c[2]!, c[0]!)));
    const at = this.p.length / 3;
    c.forEach((q, k) => { this.p.push(...q); this.n.push(...n); this.t.push(k === 1 || k === 2 ? 1 : 0, k >= 2 ? 1 : 0); });
    for (let k = 2; k < c.length; k++) this.i.push(at, at + k - 1, at + k);
    return this;
  }
  /** Both sides of a face: cloth, a feather. */
  sheet(...c: readonly P[]): this { return this.face(...c).face(...[...c].reverse()); }

  /** A log from `a` to `b`, `ra` and `rb` thick at its ends; 0 is a point. */
  limb(a: P, b: P, ra: number, rb: number, sides = 6): this {
    const d = unit(sub(b, a));
    const u = unit(cross(d, Math.abs(d[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0])), v = cross(d, u);
    const rim = (c: P, r: number, k: number): P => { const w = (2 * Math.PI * k) / sides, x = Math.cos(w) * r, y = Math.sin(w) * r; return [c[0] + u[0] * x + v[0] * y, c[1] + u[1] * x + v[1] * y, c[2] + u[2] * x + v[2] * y]; };
    for (let k = 0; k < sides; k++) {
      this.face(...(rb > 0 ? [rim(a, ra, k), rim(a, ra, k + 1), rim(b, rb, k + 1), rim(b, rb, k)] : [rim(a, ra, k), rim(a, ra, k + 1), b]));
      if (ra > 0) this.face(a, rim(a, ra, k + 1), rim(a, ra, k));
      if (rb > 0) this.face(b, rim(b, rb, k), rim(b, rb, k + 1));
    }
    return this;
  }
  box(lo: P, hi: P): this {
    const [x, y, z] = lo, [X, Y, Z] = hi;
    return this.face([x, y, Z], [X, y, Z], [X, Y, Z], [x, Y, Z]).face([X, y, z], [x, y, z], [x, Y, z], [X, Y, z])
      .face([X, y, Z], [X, y, z], [X, Y, z], [X, Y, Z]).face([x, y, z], [x, y, Z], [x, Y, Z], [x, Y, z])
      .face([x, Y, Z], [X, Y, Z], [X, Y, z], [x, Y, z]).face([x, y, z], [X, y, z], [X, y, Z], [x, y, Z]);
  }
  skin(): Skin { return { positions: new Float32Array(this.p), normals: new Float32Array(this.n), uvs: new Float32Array(this.t), indices: new Uint32Array(this.i) }; }
}

/** A cheval-de-frise, 3.4 m of log on crossed stakes, its points to -z. */
export function barricade(): Timber {
  const b = new Timber().limb([-1.7, 0.72, 0], [1.7, 0.72, 0], 0.13, 0.11, 7);
  for (let k = 0; k < 8; k++) {
    const x = -1.5 + k * 0.43, s = k % 2 === 0 ? 1 : -1, wild = Math.sin(k * 7.3) * 0.12;
    b.limb([x, 0, s * 0.62], [x + wild, 1.42 + wild, -s * 0.6], 0.055, 0.045, 5).limb([x + wild, 1.42 + wild, -s * 0.6], [x + wild * 1.3, 1.7 + wild, -s * 0.84], 0.045, 0, 5);
  }
  return b;
}

/** Arrows where a volley came down, over `spread` metres; all lean the way they flew. */
export function volley(count: number, spread: number, seed: number): { shafts: Timber; feathers: Timber } {
  const shafts = new Timber(), feathers = new Timber();
  const r = (k: number) => { const v = Math.sin((seed + k) * 91.7) * 43758.5; return v - Math.floor(v); };
  for (let k = 0; k < count; k++) {
    const a = r(k) * 6.283, d = Math.sqrt(r(k + 50)) * spread, x = Math.cos(a) * d, z = Math.sin(a) * d;
    const lx = -0.32 + (r(k + 90) - 0.5) * 0.4, lz = 0.36 + (r(k + 130) - 0.5) * 0.4, h = 0.6 + r(k + 170) * 0.18;
    const top: P = [x + lx * h, h, z + lz * h], low: P = [x + lx * h * 0.7, h * 0.7, z + lz * h * 0.7];
    shafts.limb([x, -0.06, z], top, 0.011, 0.011, 4);
    feathers.sheet([low[0] - 0.045, low[1], low[2]], [low[0] + 0.045, low[1], low[2]], [top[0] + 0.045, top[1], top[2]], [top[0] - 0.045, top[1], top[2]]);
    feathers.sheet([low[0], low[1], low[2] - 0.045], [low[0], low[1], low[2] + 0.045], [top[0], top[1], top[2] + 0.045], [top[0], top[1], top[2] - 0.045]);
  }
  return { shafts, feathers };
}

/** A round shield, domed, a bite hewn out of it. */
export function shield(): { boards: Timber; iron: Timber } {
  const boards = new Timber(), iron = new Timber();
  const at = (a: number, d: number): P => [Math.cos(a) * d, 0.12 * (1 - (d / 0.48) ** 2), Math.sin(a) * d];
  for (let k = 0; k < 20; k++) {
    const a = (k / 20) * 6.283, b = ((k + 1) / 20) * 6.283;
    if (k > 1 && k < 6) { boards.sheet(at(a, 0.09), at(b, 0.09), at(b, 0.2 + 0.05 * (k % 2)), at(a, 0.24)); continue; }
    boards.sheet(at(a, 0.09), at(b, 0.09), at(b, 0.46), at(a, 0.46));
    iron.limb(at(a, 0.47), at(b, 0.47), 0.018, 0.018, 4);
  }
  for (let k = 0; k < 10; k++) iron.face([0, 0.2, 0], at(((k + 1) / 10) * 6.283, 0.11), at((k / 10) * 6.283, 0.11));
  return { boards, iron };
}

/** A ridge tent, 4 m by 3, its door open to -z. */
export function tent(): { cloth: Timber; poles: Timber } {
  const cloth = new Timber(), poles = new Timber();
  const w = 1.6, h = 2.3, l = 2.1;
  for (const s of [-1, 1]) {
    // Each fall of cloth sags between the ridge and the pegs.
    const rows: P[][] = [0, 0.35, 0.7, 1].map((u) => [-l, -l / 3, l / 3, l].map((z, k) => [s * (w * u + 0.12 * Math.sin(u * 3.1) * -1), h * (1 - u) - (k === 1 || k === 2 ? 0.09 * (1 - u) : 0), z] as P));
    for (let a = 0; a < 3; a++) for (let b = 0; b < 3; b++) cloth.sheet(rows[a]![b]!, rows[a]![b + 1]!, rows[a + 1]![b + 1]!, rows[a + 1]![b]!);
    cloth.sheet([s * 0.35, 0, -l], [s * w, 0, -l], [0, h, -l]);
    for (const z of [-l, l]) poles.limb([s * w, 0.02, z], [s * (w + 0.7), -0.1, z * 1.15], 0.012, 0.012, 3);
  }
  cloth.sheet([-w, 0, l], [w, 0, l], [0, h, l]);
  for (const z of [-l, l]) poles.limb([0, 0, z], [0, h + 0.25, z], 0.05, 0.04, 5);
  poles.limb([0, h, -l - 0.2], [0, h, l + 0.2], 0.04, 0.04, 5);
  return { cloth, poles };
}

/** A trebuchet's trestle about its axle's foot; it throws towards -z. */
export const AXLE = 5.6;
export function trestle(): Timber {
  const t = new Timber();
  for (const s of [-1, 1]) {
    const x = s * 1.15;
    t.box([x - 0.17, 0.05, -3.6], [x + 0.17, 0.4, 4.4]);
    t.limb([x, 0.3, -2.7], [x, AXLE + 0.35, 0], 0.17, 0.15, 6).limb([x, 0.3, 2.7], [x, AXLE + 0.35, 0], 0.17, 0.15, 6);
    t.limb([x, 0.3, 0], [x, AXLE, 0], 0.13, 0.12, 6).limb([x, 2.5, -1.7], [x, 2.5, 1.7], 0.1, 0.1, 5);
    t.limb([x + s * 1.5, 0.15, 0], [x, 3.6, 0], 0.11, 0.1, 5);
  }
  for (const z of [-3.2, 0, 3.4]) t.box([-1.9, 0.06, z - 0.15], [1.9, 0.34, z + 0.15]);
  return t.limb([-1.5, AXLE, 0], [1.5, AXLE, 0], 0.13, 0.13, 8);
}
/** Its beam about the axle, at rest along +z: the long arm there, the weight's box at the other end. */
export function beam(): Timber {
  const t = new Timber().limb([0, 0, -2], [0, 0, 7.6], 0.26, 0.11, 7);
  for (const z of [-1.5, -0.5, 0.6, 2, 3.4]) t.limb([0, 0, z - 0.09], [0, 0, z + 0.09], 0.29 - z * 0.012, 0.29 - z * 0.012, 7);
  return t.box([-0.85, -2.1, -2.75], [0.85, -0.55, -1.25]).limb([-0.6, -0.6, -2], [0, 0.1, -2], 0.07, 0.07, 4).limb([0.6, -0.6, -2], [0, 0.1, -2], 0.07, 0.07, 4);
}
