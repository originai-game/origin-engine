// Boxes, rods, lumps and tiles gathered into one mesh a material, with a tone of
// its own for every piece: what the houses and the things about them are built of.

export type V3 = [number, number, number];
export type Tone = number | V3;
type Q = [number, number, number, number];

export const rng = (seed: number) => { let s = seed >>> 0; return () => { s = (s + 0x6d2b79f5) >>> 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; };
const r3 = (v: number) => Math.round(v * 1000) / 1000;
const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = (a: V3): V3 => { const l = Math.hypot(...a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
export const euler = (x: number, y: number, z: number): Q => {
  const a = Math.cos(x / 2), b = Math.sin(x / 2), c = Math.cos(y / 2), d = Math.sin(y / 2), e = Math.cos(z / 2), f = Math.sin(z / 2);
  // Turns about z, then x, then y.
  return [b * c * e + a * d * f, a * d * e - b * c * f, a * c * f - b * d * e, a * c * e + b * d * f];
};
export const turn = (q: Q, v: V3): V3 => {
  const u: V3 = [q[0], q[1], q[2]], t = cross(u, v).map((n) => 2 * n) as V3, k = cross(u, t);
  return [v[0] + q[3] * t[0] + k[0], v[1] + q[3] * t[1] + k[1], v[2] + q[3] * t[2] + k[2]];
};

export class Mesh {
  uvs: number[] = []; private piece = rng(91);
  /** How its pictures lie: "grain" along each piece from a place of its own, "wall" by the metre over the whole house, "picture" as each face says. */
  constructor(readonly lay: "none" | "grain" | "wall" | "picture" = "none", readonly tile: [number, number] = [1, 1]) {}
  positions: number[] = []; normals: number[] = []; colors: number[] = []; indices: number[] = [];
  vertex(p: V3, n: V3, tone: Tone, uv?: [number, number]) {
    if (this.lay === "wall") uv = Math.abs(n[1]) > 0.7 ? [p[0], p[2]] : [Math.abs(n[0]) > 0.7 ? p[2] + 0.7 : p[0], -p[1]];
    this.uvs.push(r3((uv?.[0] ?? 0) / this.tile[0]), r3((uv?.[1] ?? 0) / this.tile[1]));
    this.positions.push(r3(p[0]), r3(p[1]), r3(p[2])); this.normals.push(r3(n[0]), r3(n[1]), r3(n[2]));
    if (typeof tone === "number") this.colors.push(r3(tone), r3(tone), r3(tone)); else this.colors.push(r3(tone[0]), r3(tone[1]), r3(tone[2]));
    return this.positions.length / 3 - 1;
  }
  /** A flat face, its corners in order round it, turned to look along `n`. */
  face(corners: V3[], n: V3, tone: Tone, uvs?: [number, number][]) {
    const flip = dot(cross(sub(corners[1]!, corners[0]!), sub(corners[2]!, corners[0]!)), n) < 0;
    const at = corners.map((c, i) => this.vertex(c, n, tone, uvs?.[i]));
    for (let i = 1; i + 1 < at.length; i++) if (flip) this.indices.push(at[0]!, at[i + 1]!, at[i]!); else this.indices.push(at[0]!, at[i]!, at[i + 1]!);
  }
  box(c: V3, size: V3, tone: Tone = 1, q: Q = [0, 0, 0, 1]) {
    const h: V3 = [size[0] / 2, size[1] / 2, size[2] / 2], grain = h.indexOf(Math.max(...h)), du = this.piece(), dv = this.piece() * 2;
    for (let a = 0; a < 3; a++) for (const s of [-1, 1]) {
      const n: V3 = [0, 0, 0]; n[a] = s;
      const b = (a + 1) % 3, d = (a + 2) % 3;
      const corners = ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([u, v]) => { const p: V3 = [0, 0, 0]; p[a] = s * h[a]!; p[b] = u * h[b]!; p[d] = v * h[d]!; const t = turn(q, p); return [t[0] + c[0], t[1] + c[1], t[2] + c[2]] as V3; });
      const along = grain === b ? 0 : 1, uvs = ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([u, v]) => { const g = [u * h[b]!, v * h[d]!]; return [g[1 - along]! + du + a * 0.21, g[along]! + dv] as [number, number]; });
      this.face(corners, turn(q, n), tone, uvs);
    }
  }
  /** A round bar from a to b, its ends of their own tone. */
  rod(a: V3, b: V3, ra: number, rb: number, sides: number, tone: Tone = 1, end: Tone = tone) {
    const w = unit(sub(b, a)), u = unit(cross(Math.abs(w[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], w)), v = cross(w, u);
    const ring = (o: V3, r: number) => Array.from({ length: sides }, (_, i) => { const t = i / sides * Math.PI * 2, n: V3 = [u[0] * Math.cos(t) + v[0] * Math.sin(t), u[1] * Math.cos(t) + v[1] * Math.sin(t), u[2] * Math.cos(t) + v[2] * Math.sin(t)]; return { n, p: [o[0] + n[0] * r, o[1] + n[1] * r, o[2] + n[2] * r] as V3 }; });
    const A = ring(a, ra), B = ring(b, rb), long = Math.hypot(...sub(b, a)), du = this.piece(), dv = this.piece() * 2;
    const ia = A.map((x, i) => this.vertex(x.p, x.n, tone, [du + Math.abs(i / sides - 0.5) * 6 * ra, dv])), ib = B.map((x, i) => this.vertex(x.p, x.n, tone, [du + Math.abs(i / sides - 0.5) * 6 * ra, dv + long]));
    for (let i = 0; i < sides; i++) { const j = (i + 1) % sides; this.indices.push(ia[i]!, ia[j]!, ib[j]!, ia[i]!, ib[j]!, ib[i]!); }
    this.face(A.map((x) => x.p), [-w[0], -w[1], -w[2]], end); this.face(B.map((x) => x.p), w, end);
  }
  /** A body of revolution about a line up from c: [height, radius] pairs. */
  lathe(c: V3, profile: [number, number][], sides: number, tone: Tone = 1) {
    let last: number[] = [];
    profile.forEach(([y, r], k) => {
      const [y0, r0] = profile[Math.max(0, k - 1)]!, [y1, r1] = profile[Math.min(profile.length - 1, k + 1)]!;
      const row = Array.from({ length: sides + 1 }, (_, i) => { const t = i / sides * Math.PI * 2, x = Math.cos(t), z = Math.sin(t); return this.vertex([c[0] + x * r, c[1] + y, c[2] + z * r], unit([x * (y1 - y0), r0 - r1, z * (y1 - y0)]), tone); });
      if (k) for (let i = 0; i < sides; i++) this.indices.push(last[i]!, row[i]!, row[i + 1]!, last[i]!, row[i + 1]!, last[i + 1]!);
      last = row;
    });
  }
  /** A lump drawn out along y: a cob, a pepper, a pumpkin. */
  lump(c: V3, r: V3, sides: number, rings: number, tone: Tone, q: Q = [0, 0, 0, 1]) {
    let last: number[] = [];
    for (let k = 0; k <= rings; k++) {
      const p = k / rings * Math.PI, y = -Math.cos(p), s = Math.sin(p);
      const row = Array.from({ length: sides }, (_, i) => { const t = i / sides * Math.PI * 2, n: V3 = [Math.cos(t) * s, y, Math.sin(t) * s], o = turn(q, [n[0] * r[0], n[1] * r[1], n[2] * r[2]]); return this.vertex([c[0] + o[0], c[1] + o[1], c[2] + o[2]], unit(turn(q, [n[0] / r[0], n[1] / r[1], n[2] / r[2]])), tone); });
      if (k) for (let i = 0; i < sides; i++) { const j = (i + 1) % sides; this.indices.push(last[i]!, row[i]!, row[j]!, last[i]!, row[j]!, last[j]!); }
      last = row;
    }
  }
  /** A field stone: a squared lump, dented and turned, no two alike. */
  stone(c: V3, r: V3, tone: Tone, q: Q, random: () => number) {
    const sides = 10, rings = 6, from = this.positions.length / 3, bump = Array.from({ length: 14 }, () => random() * 2 - 1), square = (v: number) => Math.sign(v) * Math.pow(Math.abs(v), 0.62), at: V3[] = [];
    for (let k = 0; k <= rings; k++) for (let i = 0; i < sides; i++) {
      const p = k / rings * Math.PI, t = i / sides * Math.PI * 2, n: V3 = [Math.cos(t) * Math.sin(p), -Math.cos(p), Math.sin(t) * Math.sin(p)];
      let g = 1; for (let b = 0; b < 4; b++) g += 0.075 * Math.sin(n[0] * (2 + b) * (1 + bump[b]!) + n[1] * (3 + 2 * bump[b + 4]!) + n[2] * (2.5 + b) + bump[b + 8]! * 6);
      if (k > 0 && k < rings) g *= 0.965 + 0.07 * random();
      const o = turn(q, [square(n[0]) * r[0] * g, square(n[1]) * r[1] * g, square(n[2]) * r[2] * g]); at.push([c[0] + o[0], c[1] + o[1], c[2] + o[2]]);
    }
    const tri: number[] = [];
    for (let k = 0; k < rings; k++) for (let i = 0; i < sides; i++) { const j = (i + 1) % sides, a = k * sides + i, b = (k + 1) * sides + i, d = (k + 1) * sides + j, e = k * sides + j; if (k < rings - 1) tri.push(a, b, d); if (k > 0) tri.push(a, d, e); if (k === 0) continue; }
    const sum = at.map(() => [0, 0, 0] as V3);
    for (let i = 0; i < tri.length; i += 3) { const f = cross(sub(at[tri[i + 1]!]!, at[tri[i]!]!), sub(at[tri[i + 2]!]!, at[tri[i]!]!)); for (let j = 0; j < 3; j++) { const o = sum[tri[i + j]!]!; o[0] += f[0]; o[1] += f[1]; o[2] += f[2]; } }
    at.forEach((p, i) => { const low = Math.max(0.62, Math.min(1, 0.86 + 0.5 * (p[1] - c[1]) / r[1] * 0.4)); const t: V3 = typeof tone === "number" ? [tone * low, tone * low, tone * low] : [tone[0] * low, tone[1] * low, tone[2] * low]; const n = Math.hypot(...sum[i]!) > 0 ? unit(sum[i]!) : unit(sub(p, c)); this.vertex(p, n, t); });
    for (const i of tri) this.indices.push(from + i);
  }
  geometry() { return { kind: "bufferGeometry" as const, desc: { positions: new Float32Array(this.positions), normals: new Float32Array(this.normals), colors: new Float32Array(this.colors), ...(this.lay === "none" ? {} : { uvs: new Float32Array(this.uvs) }), indices: new Uint32Array(this.indices) } }; }
}
/** One mesh a material, made when first asked for. */
export const meshes = () => { const made: Record<string, Mesh> = {}; return { of: (name: string) => (made[name] ??= name === "timber" ? new Mesh("grain", [1, 2]) : name === "earth" ? new Mesh("wall", [2.4, 2.4]) : name === "couplet" || name === "log-end" ? new Mesh("picture") : new Mesh()), made }; };
