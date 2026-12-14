import { file, ref } from "@origingame/engine/author";

const square = (r: number) => ({
  kind: "polygon" as const,
  points: [{ x: -r, y: -r }, { x: r, y: -r }, { x: r, y: r }, { x: -r, y: r }],
});

// Cut a valley through the ridges before erosion so gullies drain down
// through the foothills. Only the lip under the circuit stays flat.
export default file.terrain({
  collision: false,
  castShadows: false,
  generate: {
    size: { x: 640, y: 640 }, columns: 385, rows: 385, seed: 31,
    noise: {
      minHeight: 2, maxHeight: 62, frequency: 4.2, octaves: 6, gain: 0.49,
      warp: 0.24, mask: { kind: "ridge", strength: 0.68 },
    },
    stages: [
      { kind: "edit", edits: [
        { kind: "flatten", area: { kind: "circle", centre: { x: -18, y: -15 }, radius: 105 }, height: 0, strength: 0.78, falloff: 146 },
        { kind: "flatten", area: square(81), height: -3, falloff: 48 },
      ] },
      { kind: "erosion", steps: 48, erosion: 0.004, deposition: 0.5, diffusion: 0.01 },
      { kind: "thermal", talus: 42, iterations: 5 },
      { kind: "edit", edits: [
        { kind: "hole", area: square(64) },
      ] },
      { kind: "materials", breakup: { wavelength: 24, octaves: 4 }, rules: [
        { layer: 0, bands: [{ input: "height", max: 12, fade: 15, breakup: 8 }] },
        { layer: 1, bands: [{ input: "height", min: 26, fade: 15, breakup: 8 }] },
        { layer: 1, weight: 2, bands: [{ input: "slope", min: 42, fade: 16, breakup: 6 }] },
        // Snow collects on high shoulders, leaving the steep ribs exposed.
        { layer: 2, weight: 6, bands: [
          { input: "height", min: 43, fade: 9, breakup: 7 },
          { input: "slope", max: 28, fade: 17, breakup: 8 },
        ] },
      ] },
    ],
  },
  layers: [
    { albedo: ref("base/textures/grass-diff"), color: [0.17, 0.38, 0.34], roughness: 0.95, tile: 16, macroTint: 0.6 },
    {
      albedo: ref("base/textures/gravel-diff"), normal: ref("base/textures/gravel-nor"),
      color: [0.23, 0.52, 0.94], roughness: 0.94, tile: 18, macroTint: 0.55, triplanar: true,
    },
    { color: [0.79, 0.87, 0.98], roughness: 0.84 },
  ],
});
