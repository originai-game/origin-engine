import { file, ref } from "@origingame/engine/author";
import { relief } from "../../lib/land.ts";
import { VALLEY, riverX } from "../../lib/river.ts";

// A river valley 768 m across. Its lie comes from lib/land.ts; water then cuts the gullies and the river's
// bed, frost brings the steep ground to scree, and the walls that are left stand as bedded cliffs.
const N = 1025;
const heights = relief(VALLEY, N) as unknown as number[];

const tex = (name: string) => ({ albedo: ref(`base/textures/${name}`), normal: ref(`base/textures/${name}#normal`) });

export default file.terrain({
  source: { kind: "heightfield", field: { columns: N, rows: N, heights } },
  generate: {
    size: { x: VALLEY, y: VALLEY }, columns: N, rows: N, seed: 41,
    strata: { thickness: 7, hard: 0.55, dip: 7, azimuth: 60, cliff: 68, fold: 5, foldLength: 260 },
    stages: [
      { kind: "gullies", wavelength: 70, strength: 0.045, octaves: 3, fadeBottom: 32, fadeTop: 62 },
      { kind: "erosion", steps: 14, erosion: 0.02, diffusion: 0.04 },
      { kind: "thermal", talus: 41, iterations: 8 },
      { kind: "water", source: 14000, width: 1.9, maxWidth: 13, depth: 0.38, maxDepth: 1.35, bank: 2.6, freeboard: 0.4, roughness: 0.045, minLength: 60, lakeArea: 200, rock: 3 },
      {
        kind: "cliffs", slope: 53, height: 13, step: 2, layer: 3, apron: 5, relief: 0.8, bed: 3.4, joint: 6.5, fracture: 0.08,
        disorder: 0.4, wear: 0.16, etch: 0.22, contrast: 0.5, talus: 0.3,
        weathering: { years: 400, latitude: 47 },
        // Only the walls the valley floor looks up at.
        mask: { areas: [{ kind: "path", width: 330, points: Array.from({ length: 13 }, (_, i) => ({ x: riverX(i * 60 - 360), y: i * 60 - 360 })) }] },
      },
      { kind: "slopes", repose: 42, gully: 26, cut: 0.22, bed: 3.4, ledge: 0.4 },
      {
        kind: "materials",
        moisture: { flow: 0.7, scale: 900, noise: 0.45, frequency: 14 },
        breakup: { wavelength: 17, octaves: 5 },
        rules: [
          // The wood's floor lies wherever nothing else does.
          { layer: 1, weight: 0.9, bands: [{ input: "slope", max: 45, fade: 6, breakup: 6 }] },
          // Meadow: the benches along the water, and glades on gentle ground.
          { layer: 0, weight: 3, bands: [{ input: "water", min: 2.2, max: 19, fade: 5, breakup: 13 }, { input: "slope", max: 17, fade: 7, breakup: 6 }] },
          { layer: 0, weight: 2, bands: [{ input: "noise", min: 0.3, fade: 0.14 }, { input: "slope", max: 24, fade: 7 }] },
          // Moss where the wood is damp.
          { layer: 4, weight: 2, bands: [{ input: "moisture", min: 0.4, fade: 0.12, breakup: 0.22 }, { input: "water", min: 9, fade: 8, breakup: 5 }, { input: "slope", max: 38, fade: 8 }] },
          // Gravel in the bed and up its bars.
          { layer: 2, weight: 7, bands: [{ input: "water", max: 1.7, fade: 1.9, breakup: 3.4 }, { input: "slope", max: 34, fade: 12 }] },
          { layer: 5, weight: 3, bands: [{ input: "talus", min: 0.4, fade: 0.3, breakup: 0.3 }] },
          { layer: 3, weight: 5, bands: [{ input: "slope", min: 46, fade: 5, breakup: 7 }] },
        ],
      },
    ],
  },
  heightBlend: 0.22,
  layers: [
    { ...tex("meadow"), tile: 2, roughness: 0.95, macroTint: 0.6, macroColor: [1.3, 1.08, 0.66] },
    { ...tex("humus"), tile: 2.2, roughness: 0.93, macroTint: 0.5, macroColor: [1.35, 1.1, 0.8], displacement: 0.05, detail: 5, detailStrength: 0.5 },
    { ...tex("gravel"), tile: 3, roughness: 0.82, heightContrast: 0.7, displacement: 0.1, cellVariation: 0.7, macroTint: 0.3 },
    { ...tex("rock"), tile: 5, roughness: 0.86, triplanar: true, bedding: 1.5, detail: 7, detailStrength: 0.7, macroTint: 0.45, macroColor: [0.72, 0.8, 0.66] },
    { ...tex("moss"), tile: 1.7, roughness: 0.96, macroTint: 0.5, macroColor: [0.75, 0.95, 0.6], displacement: 0.06 },
    { ...tex("scree"), tile: 4, roughness: 0.88, heightContrast: 0.6, displacement: 0.16, cellVariation: 0.5, macroTint: 0.4 },
  ],
});
