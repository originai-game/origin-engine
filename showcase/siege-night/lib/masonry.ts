// Solids of ashlar: a union of axis-aligned boxes, less others, as one closed
// skin. Its uvs are metres over the stone maps' repeat, so every wall of the
// castle carries one bond, and a bay that breaks cuts along it.

/** min x y z, max x y z, metres. */
export type Box = readonly [number, number, number, number, number, number];
/** The metres one repeat of the ashlar maps covers (8 courses of 0.4 m). */
export const REPEAT = { x: 4.8, y: 3.2 } as const;
export const COURSE = 0.4;

export interface Skin { positions: number[]; normals: number[]; uvs: number[]; indices: number[] }

const FACES = [
  { axis: 0, sign: 1 }, { axis: 0, sign: -1 }, { axis: 1, sign: 1 }, { axis: 1, sign: -1 }, { axis: 2, sign: 1 }, { axis: 2, sign: -1 },
] as const;

/** `solid` joined, `cut` taken out of it. `cell` splits long faces so lights and fractures have vertices to work on. */
export function masonry(solid: readonly Box[], cut: readonly Box[] = [], origin: readonly [number, number] = [0, 0], cell = 2.4): Skin {
  const lines = [0, 1, 2].map((a) => {
    const at = [...new Set([...solid, ...cut].flatMap((b) => [b[a]!, b[a + 3]!]).map((v) => Math.round(v * 1e4) / 1e4))].sort((p, q) => p - q);
    return at.flatMap((v, i) => {
      if (i === 0) return [v];
      const from = at[i - 1]!, n = Math.max(1, Math.ceil((v - from) / cell - 1e-6));
      return Array.from({ length: n }, (_, k) => from + ((v - from) * (k + 1)) / n);
    });
  }) as [number[], number[], number[]];
  const [xs, ys, zs] = lines;
  const inside = (b: Box, x: number, y: number, z: number) => x > b[0] && x < b[3] && y > b[1] && y < b[4] && z > b[2] && z < b[5];
  const nx = xs.length - 1, ny = ys.length - 1, nz = zs.length - 1;
  const full = new Uint8Array(nx * ny * nz);
  for (let k = 0; k < nz; k++) for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
    const x = (xs[i]! + xs[i + 1]!) / 2, y = (ys[j]! + ys[j + 1]!) / 2, z = (zs[k]! + zs[k + 1]!) / 2;
    if (solid.some((b) => inside(b, x, y, z)) && !cut.some((b) => inside(b, x, y, z))) full[i + nx * (j + ny * k)] = 1;
  }
  const at = (i: number, j: number, k: number) => i >= 0 && j >= 0 && k >= 0 && i < nx && j < ny && k < nz && full[i + nx * (j + ny * k)] === 1;
  const out: Skin = { positions: [], normals: [], uvs: [], indices: [] };
  for (let k = 0; k < nz; k++) for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
    if (!at(i, j, k)) continue;
    for (const { axis, sign } of FACES) {
      const n = [0, 0, 0]; n[axis] = sign;
      if (at(i + n[0]!, j + n[1]!, k + n[2]!)) continue;
      const lo = [xs[i]!, ys[j]!, zs[k]!], hi = [xs[i + 1]!, ys[j + 1]!, zs[k + 1]!];
      const u = (axis + 1) % 3, v = (axis + 2) % 3, base = out.positions.length / 3;
      for (const [a, b] of [[0, 0], [1, 0], [1, 1], [0, 1]] as const) {
        const p = [0, 0, 0];
        p[axis] = sign > 0 ? hi[axis]! : lo[axis]!;
        p[u] = a ? hi[u]! : lo[u]!;
        p[v] = b ? hi[v]! : lo[v]!;
        out.positions.push(p[0]!, p[1]!, p[2]!);
        out.normals.push(n[0]!, n[1]!, n[2]!);
        const [s, t] = axis === 0 ? [-sign * (p[2]! + origin[1]), p[1]!] : axis === 2 ? [sign * (p[0]! + origin[0]), p[1]!] : [p[0]! + origin[0], p[2]! + origin[1]];
        out.uvs.push(s / REPEAT.x, -t / REPEAT.y);
      }
      out.indices.push(...(sign > 0 ? [base, base + 1, base + 2, base, base + 2, base + 3] : [base, base + 2, base + 1, base, base + 3, base + 2]));
    }
  }
  return out;
}

/** Merlons along x from x0 to x1 on a parapet: `width` of stone, then as much of a gap less a little. */
export function merlons(x0: number, x1: number, y0: number, y1: number, z0: number, z1: number, count: number): Box[] {
  const pitch = (x1 - x0) / count, w = pitch * 0.6;
  return Array.from({ length: count }, (_, i) => { const c = x0 + pitch * (i + 0.5); return [c - w / 2, y0, z0, c + w / 2, y1, z1] as const; });
}

/** The same boxes with x and z exchanged. */
export const turned = (boxes: readonly Box[]): Box[] => boxes.map(([a, b, c, d, e, f]) => [c, b, a, f, e, d]);
/** The same boxes moved. */
export const moved = (boxes: readonly Box[], x: number, y: number, z: number): Box[] => boxes.map(([a, b, c, d, e, f]) => [a + x, b + y, c + z, d + x, e + y, f + z]);
