import { file } from "@origingame/engine/author";
import { COAST, coastHeight } from "../../lib/coast.ts";

const heights: number[] = [];
const step = COAST.size / (COAST.samples - 1);
for (let r = 0; r < COAST.samples; r++) {
  for (let c = 0; c < COAST.samples; c++) heights.push(coastHeight(c * step - COAST.size / 2, r * step - COAST.size / 2 + COAST.middle));
}

// The harbour's coast: hard, bedded rock standing out of the sea, wet and black
// where the waves reach it, turf on the tops.
export default file.terrain({
  source: { kind: "heightfield", field: { columns: COAST.samples, rows: COAST.samples, heights } },
  generate: {
    size: { x: COAST.size, y: COAST.size }, columns: COAST.samples, rows: COAST.samples, seed: 4, sea: 0,
    stages: [
      { kind: "cliffs", slope: 42, height: 4, step: 0.75, layer: 1, bed: 1.6, joint: 2.4, fracture: 0.4, disorder: 0.6, wear: 0.15, lamina: 0.6, etch: 0.2, swell: 0.1, talus: 0.12, batter: 12 },
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "slope", max: 30, fade: 8, breakup: 6 }, { input: "height", min: 6, fade: 2, breakup: 2 }] },
        { layer: 1, bands: [{ input: "slope", min: 30, max: 90, fade: 8, breakup: 6 }] },
        { layer: 2, bands: [{ input: "height", max: 5, fade: 2, breakup: 1.5 }] },
      ] },
    ],
  },
  layers: [
    { color: [0.05, 0.065, 0.025], roughness: 0.95 },
    { color: [0.13, 0.12, 0.11], roughness: 0.8, triplanar: true },
    { color: [0.06, 0.057, 0.052], roughness: 0.6, triplanar: true },
  ],
});
