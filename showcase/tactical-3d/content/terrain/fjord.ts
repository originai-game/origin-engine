import { file, ref } from "@origingame/engine/author";

// Reinefjorden in Lofoten at a quarter of its size, so the peaks keep the angles they have from
// the shore: Olstinden's pyramid to the north-west, the ridge behind Reine to the north, the
// frozen fjord to the east. The outpost stands on the shore at the terrain's centre.
//
//   bun scripts/terrain-dem.ts fetch --bbox 12.9311,67.9570,13.0783,68.0121 --samples 1025 \
//     --horizontal 0.25 --vertical 0.25 --out showcase/tactical-3d/assets/terrain/reine.png
//
// `generate.size` is that run's (assets/terrain/reine.json, which also holds the data's required
// attribution). `height` is the run's less the shore's 4.8 m under the pad, so the pad is at 0.
export default file.terrain({
  collision: true,
  castShadows: false,
  source: { kind: "image", source: "assets/terrain/reine.png", height: [-4.865, 206.157] },
  generate: {
    size: { x: 1540.058, y: 1536.402 }, columns: 1025, rows: 1023, seed: 13,
    stages: [
      { kind: "edit", edits: [
        { kind: "flatten", area: { kind: "polygon", points: [{ x: -25, y: -25 }, { x: 25, y: -25 }, { x: 25, y: 25 }, { x: -25, y: 25 }] }, height: 0, falloff: 26 },
        { kind: "flatten", area: { kind: "path", width: 1.4, points: [{ x: -26, y: 12 }, { x: -12, y: 10.5 }, { x: 4, y: 11.8 }, { x: 22, y: 10.2 }] }, height: -1.2, falloff: 1.6 },
      ] },
      { kind: "materials", breakup: { wavelength: 24 }, rules: [
        { layer: 0, bands: [{ input: "slope", min: 40, fade: 8, breakup: 5 }] },
        { layer: 1, bands: [{ input: "slope", max: 33, fade: 8, breakup: 5 }] },
        { layer: 2, bands: [{ input: "slope", min: 27, max: 45, fade: 6, breakup: 6 }] },
      ] },
    ],
  },
  heightBlend: 0.5,
  layers: [
    // Bare gneiss on the faces too steep to hold snow.
    {
      albedo: ref("base/textures/gneiss-albedo"),
      normal: ref("base/textures/gneiss-normal"),
      roughness: 0.6,
      tile: 4,
      triplanar: true,
      antiTiling: 0.6,
      normalStrength: 1.4,
      macroTint: 0.4,
      macroRelief: 0.8,
    },
    // Wind-packed snow on everything gentler.
    {
      albedo: ref("base/textures/windslab-albedo"),
      normal: ref("base/textures/windslab-normal"),
      color: [0.9, 0.95, 1.0],
      roughness: 0.7,
      tile: 3,
      antiTiling: 0.7,
      macroTint: 0.25,
      macroRelief: 0.35,
      cover: 0.6,
    },
    // Frozen scree where the snow thins out under the faces.
    {
      albedo: ref("base/textures/scree-albedo"),
      normal: ref("base/textures/scree-normal"),
      roughness: 0.62,
      tile: 3,
      antiTiling: 0.7,
      macroTint: 0.4,
      macroRelief: 0.5,
    },
  ],
});
