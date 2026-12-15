import { file, ref } from "@origingame/engine/author";

const tex = (name: string) => ref(`base/terrain/textures/${name}`);

// Stromboli north of the playable island. Keep the coast at 1:16 and scale up
// the relief of the measured cone to carry its silhouette across the strait.
//
//   bun scripts/terrain-dem.ts fetch --bbox 15.17,38.765,15.26,38.825 --samples 257 --zoom 13 \
//     --horizontal 0.0625 --vertical 0.0625 --out showcase/open-world/assets/terrain/stromboli.png
//
// `generate.size` is that run's (assets/terrain/stromboli.json, which also
// holds the data's required attribution). The data has no seabed: the sea is
// 0 m to the box's edges, so the game stands the terrain a few metres under
// its own sea.
export default file.terrain({
  source: { kind: "image", source: "assets/terrain/stromboli.png", height: [-0.45, 93.125] },
  generate: {
    size: { x: 488.676, y: 416.293 },
    columns: 257,
    rows: 219,
    seed: 9,
    sea: 0,
    stages: [
      { kind: "gullies", wavelength: 44, strength: 0.09, octaves: 3, fadeBottom: 2, fadeTop: 22 },
      { kind: "materials", breakup: { wavelength: 32 }, rules: [
        { layer: 0, weight: 3, bands: [{ input: "height", max: 40, fade: 13, breakup: 17 }, { input: "slope", max: 37, fade: 9 }, { input: "drainage", max: 0.18, fade: 0.4 }] },
        { layer: 1, bands: [{ input: "slope", min: 35, fade: 14 }] },
        { layer: 1, weight: 2, bands: [{ input: "ridge", min: 0.45, fade: 0.4 }] },
        { layer: 2, bands: [{ input: "height", min: 60, fade: 25, breakup: 10 }] },
        { layer: 2, weight: 3, bands: [{ input: "drainage", min: 0.55, fade: 0.45 }] },
      ] },
    ],
  },
  tile: 32,
  collision: false,
  layers: [
    // Scrub on the lower, gentler flanks.
    {
      albedo: tex("aerial_grass_rock_diff_1k"),
      normal: tex("aerial_grass_rock_nor_gl_1k"),
      color: [0.34, 0.68, 0.24],
      roughness: 0.94,
      tile: 9,
      antiTiling: 0.7,
      macroTint: 0.55,
      surfaceOnly: true,
    },
    // Dark lava and ash: the steep faces and everything above the scrub line.
    {
      albedo: tex("rock_face_03_grey_1k"),
      normal: tex("rock_face_03_nor_gl_1k"),
      color: [0.42, 0.4, 0.39],
      roughness: 0.92,
      tile: 14,
      triplanar: true,
      antiTiling: 0.5,
      normalStrength: 1.5,
      macroTint: 0.45,
      macroRelief: 0.8,
    },
    {
      albedo: tex("rock_face_03_grey_1k"),
      normal: tex("rock_face_03_nor_gl_1k"),
      color: [0.26, 0.24, 0.24],
      roughness: 0.95,
      tile: 14,
      triplanar: true,
      antiTiling: 0.5,
      macroRelief: 0.65,
    },
  ],
});
