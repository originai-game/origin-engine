import { type V3, euler, meshes, rng } from "./mesh.ts";

// The small things of the village, each standing on y = 0 unless it says otherwise.
const pick = (r: () => number, a: number, b: number) => a + (b - a) * r();

/** A pack basket woven of split bamboo and filled with greens, its back at z = 0 against the bearer's, y = 0 at its middle. */
export function basket() {
  const M = meshes(), r = rng(4), straw = M.of("straw"), z = -0.2;
  const at = (t: number) => 0.125 + 0.075 * Math.pow(t, 0.7), H = 0.5, y0 = -0.26;
  const rows = 22, n = 26;
  for (let j = 0; j < rows; j++) for (let i = 0; i < n; i++) {
    const a = (i + (j % 2) * 0.5) / n * Math.PI * 2, rr = at((j + 0.5) / rows) + (i % 2 ? 0.004 : 0);
    straw.box([Math.cos(a) * rr, y0 + (j + 0.5) * H / rows, z + Math.sin(a) * rr * 0.85], [rr * Math.PI * 2 / n * 1.04, H / rows * 0.94, 0.006], pick(r, 0.55, 1.15), euler(0, -a + Math.PI / 2, 0));
  }
  M.of("dark").lathe([0, y0 + 0.01, z], [[0, 0.01], [0, 0.11], [0.4, 0.18], [0.42, 0.01]], 14);
  for (let i = 0; i < 26; i++) { const a = i / 26 * 6.283, b = (i + 1) / 26 * 6.283; for (const h of [0.5, 0.48]) straw.rod([Math.cos(a) * 0.206, y0 + h, z + Math.sin(a) * 0.176], [Math.cos(b) * 0.206, y0 + h, z + Math.sin(b) * 0.176], 0.011, 0.011, 6, 0.85); }
  for (let i = 0; i < 60; i++) { const a = r() * 6.28, d = Math.sqrt(r()) * 0.17, h = pick(r, 0.12, 0.24); M.of("leaf").lump([Math.cos(a) * d, y0 + H + h * 0.3, z + Math.sin(a) * d * 0.85], [0.045, h * 0.8, 0.012], 6, 5, [pick(r, 0.8, 1.6), pick(r, 0.8, 1.7), 0.8], euler(Math.sin(a) * 0.7 * r(), r() * 6.28, -Math.cos(a) * 0.7 * r())); }
  // Straps over the shoulders.
  for (const s of [-1, 1]) { const p: V3[] = [[s * 0.1, 0.16, -0.03], [s * 0.12, 0.245, 0.04], [s * 0.125, 0.23, 0.12], [s * 0.128, 0.13, 0.215], [s * 0.14, 0.03, 0.245], [s * 0.172, -0.05, 0.225], [s * 0.21, -0.12, 0.15], [s * 0.222, -0.16, 0.05], [s * 0.15, -0.18, -0.05]]; for (let i = 0; i + 1 < p.length; i++) M.of("straw").rod(p[i]!, p[i + 1]!, 0.016, 0.016, 7, 0.55); }
  return M.made;
}
/** A round hat of plaited straw, y = 0 at the brow. */
export function hat() {
  const M = meshes(), r = rng(9), straw = M.of("straw"), n = 40;
  const ring = (a: [number, number], b: [number, number], tone: number) => { for (let i = 0; i < n; i++) { const p = i / n * 6.283, q = (i + 1) / n * 6.283, c = (e: [number, number], t: number): V3 => [Math.cos(t) * e[0], e[1], Math.sin(t) * e[0]]; const k = tone * pick(r, 0.85, 1.12), up: V3 = [Math.cos(p) * (b[1] - a[1]), Math.max(0.05, a[0] - b[0]), Math.sin(p) * (b[1] - a[1])], l = Math.hypot(...up); const nn: V3 = [up[0] / l, up[1] / l, up[2] / l]; straw.face([c(a, p), c(a, q), c(b, q), c(b, p)], nn, k); straw.face([c(a, p), c(a, q), c(b, q), c(b, p)], [-nn[0], -nn[1], -nn[2]], k * 0.6); } };
  for (let j = 0; j < 9; j++) { const e = (t: number): [number, number] => [0.27 - 0.135 * t, -0.045 + 0.045 * Math.pow(t, 0.6)]; ring(e(j / 9), e((j + 1) / 9), j % 2 ? 0.95 : 1.1); }
  straw.lathe([0, 0, 0], [[0, 0.134], [0.02, 0.134], [0.045, 0.131], [0.066, 0.122], [0.083, 0.104], [0.093, 0.075], [0.099, 0.04], [0.1, 0.004]], 44, 0.95);
  M.of("red-paper").lathe([0, 0.004, 0], [[0, 0.139], [0.022, 0.136]], 30, 0.5);
  return M.made;
}
/** A rick of rice straw round a pole. */
export function rick() {
  const M = meshes(), r = rng(12), straw = M.of("straw");
  straw.lathe([0, 0, 0], [[0, 0.8], [0.5, 1.0], [1.2, 1.12], [1.6, 1.05], [2.3, 0.55], [2.75, 0.14], [2.9, 0.05]], 22, 0.6);
  for (let i = 0; i < 1500; i++) { const y = Math.pow(r(), 0.8) * 2.7, a = r() * 6.28, R = y < 1.2 ? 0.82 + 0.26 * y : y < 1.6 ? 1.12 : 1.12 - 0.85 * (y - 1.6), l = pick(r, 0.25, 0.6), s = y > 1.4 ? 0.75 : 0.18; const p: V3 = [Math.cos(a) * R, y + 0.1, Math.sin(a) * R]; straw.rod(p, [Math.cos(a) * (R + s * l), y + 0.1 - l, Math.sin(a) * (R + s * l) + pick(r, -0.06, 0.06)], 0.012, 0.005, 3, pick(r, 0.6, 1.35)); }
  M.of("timber").rod([0, 2.5, 0], [0.05, 3.5, 0], 0.035, 0.025, 7, 0.9);
  return M.made;
}
/** A cabbage, loose-leaved. */
export function cabbage() {
  const M = meshes(), r = rng(3), leaf = M.of("leaf");
  leaf.lump([0, 0.12, 0], [0.1, 0.1, 0.1], 8, 6, [1.7, 1.75, 1.6]);
  for (let i = 0; i < 15; i++) { const a = i * 2.4, k = i / 15, tilt = 0.35 + 0.95 * k, d = 0.07 + 0.12 * k; leaf.lump([Math.cos(a) * d, 0.12 - 0.04 * k, Math.sin(a) * d], [0.1 + 0.03 * k, 0.14, 0.012], 7, 5, [1.5 - 0.5 * k, 1.6 - 0.35 * k, 1.1 - 0.3 * k], euler(tilt, -a + Math.PI / 2, 0)); }
  void r; return M.made;
}
/** Two metres of a fence of split bamboo, along x. */
export function fence() {
  const M = meshes(), r = rng(6), cane = M.of("straw");
  for (let i = 0; i < 19; i++) { const x = -1 + (i + 0.5) * 2 / 19 + pick(r, -0.02, 0.02), h = pick(r, 0.7, 1.02); cane.rod([x, -0.2, 0.012], [x + pick(r, -0.05, 0.05), h, 0.012 + pick(r, -0.03, 0.03)], 0.014, 0.011, 6, pick(r, 0.5, 1.05)); }
  for (const y of [0.28, 0.66]) for (const z of [-0.012, 0.036]) cane.rod([-1.03, y + pick(r, -0.02, 0.02), z], [1.03, y + pick(r, -0.02, 0.02), z], 0.013, 0.013, 6, pick(r, 0.6, 1));
  for (const x of [-0.98, 0.98]) M.of("timber").rod([x, -0.3, 0], [x, 1.05, 0], 0.035, 0.03, 7, 0.85);
  return M.made;
}
/** Washing on a bamboo pole between two forked posts, along x. */
export function washing() {
  const M = meshes(), r = rng(15), wood = M.of("timber"), cane = M.of("straw"), cloth = M.of("cloth");
  for (const s of [-1, 1]) for (const k of [-1, 1]) wood.rod([s * 1.7, -0.1, k * 0.35], [s * 1.7, 1.95, -k * 0.06], 0.03, 0.024, 7, 0.9);
  cane.rod([-2.1, 1.83, 0], [2.1, 1.85, 0], 0.024, 0.018, 8, 1);
  const sheet = (x: number, w: number, h: number, tone: V3, sleeves: boolean) => {
    const nx = 14, ny = 12, p = (i: number, j: number): V3 => { const u = i / nx, v = j / ny; return [x + (u - 0.5) * w * (1 - 0.05 * v), 1.83 - v * h, (0.012 + 0.07 * v) * Math.sin(u * 13 + x * 5) + 0.05 * v * v * Math.sin(u * 3 + x)]; };
    const at: number[][] = []; for (let j = 0; j <= ny; j++) { at.push([]); for (let i = 0; i <= nx; i++) { const s = (0.012 + 0.07 * j / ny) * 13 / w * Math.cos(i / nx * 13 + x * 5), l = Math.hypot(s, 1), k = 0.9 + 0.1 * Math.cos(i / nx * 13 + x * 5); at[j]!.push(cloth.vertex(p(i, j), [-s / l, 0, 1 / l], [tone[0] * k, tone[1] * k, tone[2] * k])); } }
    for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) cloth.indices.push(at[j]![i]!, at[j + 1]![i]!, at[j + 1]![i + 1]!, at[j]![i]!, at[j + 1]![i + 1]!, at[j]![i + 1]!);
    if (sleeves) for (const s of [-1, 1]) cloth.box([x + s * (w / 2 + 0.1), 1.62, 0.02], [0.22, 0.42, 0.03], tone, euler(0, 0, s * 0.35));
  };
  sheet(-1.25, 0.62, 0.72, [0.35, 0.5, 0.85], true); sheet(-0.2, 0.75, 1.15, [1.3, 1.25, 1.2], false); sheet(0.62, 0.55, 0.68, [1.1, 0.28, 0.22], true); sheet(1.35, 0.42, 0.95, [0.3, 0.31, 0.34], false);
  void r; return M.made;
}
/** The ears of a few rice plants, bowed under their grain. */
export function ears() {
  const M = meshes(), r = rng(31), grain = M.of("grain"), stem = M.of("straw");
  for (let i = 0; i < 9; i++) {
    const a = r() * 6.28, x = pick(r, -0.16, 0.16), z = pick(r, -0.16, 0.16), top = pick(r, 0.66, 0.84), reach = pick(r, 0.14, 0.24), drop = pick(r, 0.1, 0.2), p = (t: number): V3 => [x + Math.cos(a) * reach * t * t * 1.1, t < 0.55 ? top * t / 0.55 : top + 0.05 * Math.sin((t - 0.55) / 0.45 * 3.1) - drop * Math.pow((t - 0.55) / 0.45, 2), z + Math.sin(a) * reach * t * t * 1.1];
    for (let k = 0; k < 6; k++) stem.rod(p(0.4 + k * 0.1), p(0.5 + k * 0.1), 0.0022, 0.0018, 3, 0.9);
    for (let k = 0; k < 34; k++) { const t = 0.6 + 0.4 * k / 34, c = p(t), b = r() * 6.28, o = 0.011; grain.lump([c[0] + Math.cos(b) * o, c[1] - 0.004, c[2] + Math.sin(b) * o], [0.0042, 0.0095, 0.0042], 4, 2, pick(r, 0.75, 1.25), euler(Math.sin(b) * 0.5, 0, -Math.cos(b) * 0.5)); }
  }
  return M.made;
}
/** A clump of silvergrass gone to straw: arching blades, and stems whose plumes hang to one side. */
export function silvergrass() {
  const M = meshes(), r = rng(21), blade = M.of("reed-blade"), plume = M.of("plume");
  // A flat strip along a bending line, `width` across at its broadest.
  const strip = (m: typeof blade, root: V3, turn: number, height: number, reach: number, width: number, steps: number, tone: number) => {
    const c = Math.cos(turn), s = Math.sin(turn), at = (t: number): V3 => [root[0] + c * reach * t * t, root[1] + height * (t - 0.32 * t * t * t * Math.min(1, reach / height * 1.6)), root[2] + s * reach * t * t];
    const half = (t: number) => width / 2 * Math.min(1, 0.45 + 3 * t) * Math.pow(1 - t, 0.6);
    for (let i = 0; i < steps; i++) {
      const t = i / steps, u = (i + 1) / steps, a = at(t), b = at(u), p = half(t), q = Math.max(0.0006, half(u));
      m.face([[a[0] - s * p, a[1], a[2] + c * p], [a[0] + s * p, a[1], a[2] - c * p], [b[0] + s * q, b[1], b[2] - c * q], [b[0] - s * q, b[1], b[2] + c * q]], [-c * 0.5, 0.86, -s * 0.5], tone * (0.75 + 0.35 * u));
    }
    return at(1);
  };
  for (let i = 0; i < 70; i++) { const a = r() * 6.283, d = Math.sqrt(r()) * 0.16, h = pick(r, 0.7, 1.5); strip(blade, [Math.cos(a) * d, 0, Math.sin(a) * d], a + pick(r, -0.6, 0.6), h, h * pick(r, 0.3, 0.95), pick(r, 0.009, 0.017), 6, pick(r, 0.65, 1.3)); }
  for (let i = 0; i < 11; i++) {
    const a = r() * 6.283, d = Math.sqrt(r()) * 0.12, h = pick(r, 1.45, 2), lean = pick(r, 0.12, 0.4), side = a + pick(r, -0.5, 0.5), root: V3 = [Math.cos(a) * d, 0, Math.sin(a) * d];
    const at = (t: number): V3 => [root[0] + Math.cos(side) * lean * t * t, h * t, root[2] + Math.sin(side) * lean * t * t];
    for (let k = 0; k < 5; k++) blade.rod(at(k / 5), at((k + 1) / 5), 0.0035, 0.003, 3, 1);
    const n = 46, long = pick(r, 0.24, 0.34);
    for (let k = 0; k < n; k++) { const t = k / n, p = at(1 - (1 - t) * long / h), turn = side + pick(r, -1.1, 1.1), l = pick(r, 0.1, 0.17) * (1 - 0.45 * t); strip(plume, p, turn, l * pick(r, 0.45, 0.9), l * pick(r, 0.5, 0.9), 0.006, 3, pick(r, 0.75, 1.2)); }
  }
  return M.made;
}
