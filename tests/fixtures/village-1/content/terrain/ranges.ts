import { file, ref } from "@origingame/engine/author";
import { noise } from "../../lib/land.ts";

// The ranges beyond the valley, 9 km across: a gap where the valley itself
// lies, then ridge behind ridge, higher the farther north.
const N = 1025, SIZE = 9000, heights: number[] = [];
const ridge = (x: number, y: number) => {
  let sum = 0, amp = 1, total = 0;
  for (let o = 0; o < 5; o++) { const v = noise(x + o * 13.7, y + o * 5.3), n = o < 2 ? 1 - Math.sqrt(v * v + 0.012) : 0.5 + 0.5 * v; sum += amp * n; total += amp; amp *= 0.47; const nx = x * 1.6 - y * 1.2; y = x * 1.2 + y * 1.6; x = nx; }
  return sum / total;
};
const step = (a: number, b: number, v: number) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a))); return t * t * (3 - 2 * t); };
for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) {
  const x = (i / (N - 1) - 0.5) * SIZE, z = (j / (N - 1) - 0.5) * SIZE, r = Math.hypot(x, z);
  const north = step(1500, -2600, z), west = step(-200, -1500, x) * step(-900, 300, z);
  const rise = step(330, 2600, r) * (210 + 430 * north) * (1 - 0.45 * west);
  const valley = step(60, 520, Math.abs(x - 220 * Math.sin(z / 700) * step(300, 900, Math.abs(z))));
  heights.push(Math.round((-60 + step(300, 480, r) * 40 + rise * (1.9 * Math.max(0, ridge(x / 1500 + 3.1, z / 1500 + 8.2) - 0.42) + 0.25) * (0.25 + 0.75 * valley)) * 100) / 100);
}
export default file.terrain({
  source: { kind: "heightfield", field: { columns: N, rows: N, heights: new Float32Array(heights) as unknown as number[] } },
  generate: {
    size: { x: SIZE, y: SIZE }, columns: N, rows: N, seed: 4,
    stages: [
      { kind: "gullies", wavelength: 420, strength: 0.1, octaves: 4, fadeBottom: 40, fadeTop: 160 },
      { kind: "erosion", steps: 12 },
      { kind: "materials", breakup: { wavelength: 260, octaves: 5 }, rules: [
        { layer: 0, bands: [{ input: "slope", max: 66, fade: 5, breakup: 10 }] },
        { layer: 1, bands: [{ input: "slope", min: 65, fade: 5, breakup: 10 }] },
      ] },
    ],
  },
  collision: false,
  layers: [
    { albedo: ref("base/textures/canopy"), normal: ref("base/textures/canopy-normal"), tile: 170, roughness: 1, macroTint: 0.5, macroColor: [1.3, 1.1, 0.75] },
    { albedo: ref("base/textures/rock"), normal: ref("base/textures/rock#normal"), tile: 60, roughness: 0.95, triplanar: true },
  ],
});
