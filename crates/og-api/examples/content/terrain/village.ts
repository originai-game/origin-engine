import { file, ref } from "@origingame/engine/author";

// The ground a village stands on, 192 m across: a rolling meadow, a lane worn
// through it with a second one off it, and plots along both. The wheels keep
// two ruts bare and leave grass between them. base/buildings/village fills the
// plots and base/scatter/village walls and plants them.

const any = { min: -1e9, max: 1e9, fade: 0 };

export default file.terrain({
  generate: {
    size: { x: 192, y: 192 }, columns: 385, rows: 385, seed: 12,
    noise: { minHeight: 0, maxHeight: 11, octaves: 3, frequency: 1.1, gain: 0.35 },
    stages: [
      {
        kind: "roads",
        paths: [
          [{ x: -92, y: 24 }, { x: -48, y: 9 }, { x: -14, y: 13 }, { x: 16, y: -2 }, { x: 52, y: -5 }, { x: 92, y: -28 }],
          [{ x: 16, y: -2 }, { x: 24, y: 26 }, { x: 15, y: 54 }, { x: 28, y: 92 }],
        ],
        // The village's middle: plots lie along the roads near a site.
        sites: { count: 1, slope: { min: 0, max: 10, fade: 5 }, height: any, water: any },
        section: {
          parts: [
            { name: "crown", width: 0.4, top: { x: 0.05, y: 0.02 }, layer: 0 },
            { name: "rut", width: 0.55, top: { x: -0.05, y: -0.05 }, layer: 1 },
            { name: "deck", width: 0.6, top: { x: 0.02, y: 0.02 }, layer: 1 },
            { name: "verge", width: 0.9, top: { x: 0, y: -0.05 }, layer: 0 },
          ],
        },
        vary: { seed: 3, holes: 2 },
      },
      { kind: "plots", seed: 5, radius: 120, minWidth: 14, maxWidth: 20, minDepth: 17, maxDepth: 21, setback: 3.5, gap: 4, slope: 14, bank: 5 },
      {
        kind: "materials",
        rules: [
          { layer: 0, bands: [{ input: "slope", max: 60, fade: 5 }] },
          // Trodden earth, where the ground is worn or steep.
          { layer: 1, bands: [{ input: "slope", min: 26, fade: 8, breakup: 9 }], weight: 2 },
        ],
      },
    ],
  },
  heightBlend: 0.25,
  layers: [
    { albedo: ref("base/textures/meadow"), normal: ref("base/textures/meadow#normal"), tile: 2, roughness: 0.95, macroTint: 0.6, macroColor: [1.25, 1.05, 0.7] },
    { albedo: ref("base/textures/gravel"), normal: ref("base/textures/gravel#normal"), color: [0.95, 0.8, 0.6], tile: 2.4, roughness: 0.95, displacement: 0.03 },
  ],
});
