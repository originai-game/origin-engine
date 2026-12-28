import { file, ref } from "@origingame/engine/author";
import { relief } from "../../lib/land.ts";
import { VALLEY } from "../../lib/river.ts";

// The country round the valley, 7 km of it, seen and never walked. It has the valley's own shape, and lies
// under the valley's ground where the two overlap.
const SIZE = 7168, N = 897, STEP = SIZE / (N - 1);
const land = relief(SIZE, N);
for (let k = 0; k < land.length; k++) {
  const x = (k % N) * STEP - SIZE / 2, z = Math.floor(k / N) * STEP - SIZE / 2;
  land[k] = land[k]! - 3 - Math.min(60, Math.max(0, VALLEY / 2 + STEP - Math.max(Math.abs(x), Math.abs(z))) * 1.2);
}
const heights = land as unknown as number[];
const tex = (name: string) => ({ albedo: ref(`base/textures/${name}`), normal: ref(`base/textures/${name}#normal`) });

export default file.terrain({
  source: { kind: "heightfield", field: { columns: N, rows: N, heights } },
  collision: false,
  generate: {
    size: { x: SIZE, y: SIZE }, columns: N, rows: N, seed: 7,
    stages: [
      { kind: "gullies", wavelength: 420, strength: 0.055, octaves: 3, fadeBottom: 150, fadeTop: 260 },
      { kind: "thermal", talus: 44, iterations: 40 },
      {
        kind: "materials",
        breakup: { wavelength: 260, octaves: 5 },
        rules: [
          { layer: 0, weight: 1, bands: [{ input: "slope", max: 46, fade: 6, breakup: 9 }, { input: "height", max: 640, fade: 70, breakup: 120 }] },
          { layer: 1, weight: 1, bands: [{ input: "height", min: 620, fade: 90, breakup: 120 }, { input: "slope", max: 36, fade: 8, breakup: 9 }] },
          { layer: 2, weight: 1.6, bands: [{ input: "slope", min: 47, fade: 5, breakup: 9 }] },
        ],
      },
    ],
  },
  heightBlend: 0.2,
  layers: [
    { ...tex("moss"), color: [0.42, 0.5, 0.42], tile: 9, roughness: 1, macroTint: 0.5, macroColor: [0.7, 0.85, 0.7] },
    { ...tex("meadow"), color: [1.25, 1.05, 0.8], tile: 12, roughness: 1, macroTint: 0.6 },
    { ...tex("rock"), tile: 40, roughness: 0.92, triplanar: true, bedding: 24, macroTint: 0.4 },
  ],
});
