import { file, ref } from "@origingame/engine/author";

const square = (r: number) => ({
  kind: "polygon" as const,
  points: [{ x: -r, y: -r }, { x: r, y: -r }, { x: r, y: r }, { x: -r, y: r }],
});

// Broad massifs first. The 8 m branches span almost five samples; the
// altitude fade keeps the flat overlap under the circuit intact.
export default file.terrain({
  collision: false,
  castShadows: false,
  generate: {
    size: { x: 640, y: 640 }, columns: 385, rows: 385, seed: 31,
    noise: {
      minHeight: 3, maxHeight: 128, frequency: 2.4, octaves: 3, gain: 0.28,
      warp: 0.09, mask: { kind: "ridge", strength: 0.3 },
    },
    stages: [
      { kind: "edit", edits: [
        { kind: "flatten", area: { kind: "circle", centre: { x: -18, y: -15 }, radius: 110 }, height: 0, strength: 0.84, falloff: 178 },
        { kind: "flatten", area: square(81), height: -3, falloff: 66 },
      ] },
      { kind: "gullies", wavelength: 64, strength: 0.095, octaves: 4, fadeBottom: 3, fadeTop: 34 },
      { kind: "edit", edits: [
        { kind: "hole", area: square(64) },
      ] },
      { kind: "materials", breakup: { wavelength: 24, octaves: 4 }, rules: [
        { layer: 0, bands: [{ input: "height", max: 30, fade: 28, breakup: 8 }] },
        { layer: 1, bands: [{ input: "height", min: 55, fade: 28, breakup: 8 }] },
        { layer: 1, weight: 1.2, bands: [{ input: "slope", min: 53, fade: 15, breakup: 6 }] },
        { layer: 3, weight: 3, bands: [{ input: "ridge", min: 0.52, fade: 0.42 }] },
        { layer: 3, weight: 1.5, bands: [{ input: "slope", min: 43, fade: 15 }, { input: "noise", min: 0.23, fade: 0.45 }] },
        { layer: 2, weight: 8, bands: [{ input: "drainage", min: 0.51, fade: 0.13 }, { input: "height", min: 55, fade: 10, breakup: 8 }] },
        // Snow collects on high shoulders, leaving the steep ribs exposed.
        { layer: 2, weight: 9, bands: [
          { input: "height", min: 73, fade: 5, breakup: 12 },
          { input: "slope", max: 51, fade: 5, breakup: 10 },
        ] },
      ] },
    ],
  },
  layers: [
    { albedo: ref("base/textures/grass-diff"), color: [0.17, 0.38, 0.34], roughness: 0.95, tile: 16, macroTint: 0.6 },
    {
      albedo: ref("base/textures/gravel-diff"), normal: ref("base/textures/gravel-nor"),
      color: [0.32, 0.56, 0.93], roughness: 0.94, tile: 13, macroTint: 0.55, triplanar: true,
    },
    { color: [0.79, 0.87, 0.98], roughness: 0.84 },
    {
      albedo: ref("base/textures/rock_face_03_grey_1k"), normal: ref("base/textures/rock_face_03_nor_gl_1k"),
      color: [0.74, 0.79, 0.87], roughness: 0.91, tile: 38, triplanar: true, macroTint: 0.6, normalStrength: 1.6,
    },
  ],
});
