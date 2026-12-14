import { file, ref } from "@origingame/engine/author";

const tex = (name: string) => ref(`base/terrain/textures/${name}`);

// Stromboli, the real island, at one sixteenth of its size: the neighbouring
// island north of the playable one. Its heights are real elevation data, not
// generated:
//
//   bun scripts/terrain-dem.ts fetch --bbox 15.17,38.765,15.26,38.825 --samples 257 --zoom 13 \
//     --horizontal 0.0625 --vertical 0.0625 --out showcase/open-world/assets/terrain/stromboli.png
//
// `generate.size` and `height` are that run's (assets/terrain/stromboli.json, which also
// holds the data's required attribution). The data has no seabed: the sea is
// 0 m to the box's edges, so the game stands the terrain a few metres under
// its own sea.
export default file.terrain({
  source: { kind: "image", source: "assets/terrain/stromboli.png", height: [-0.27, 55.875] },
  // The elevation data is 30 m a sample at the island's true size: its flanks come out smooth. Water and slope cut
  // the gullies and scree chutes the data is too coarse to hold.
  generate: {
    size: { x: 488.676, y: 416.293 },
    columns: 257,
    rows: 219,
    seed: 9,
    sea: 0,
    stages: [
      { kind: "erosion", steps: 45, erosion: 0.004, deposition: 0.6, diffusion: 0.01 },
      { kind: "thermal", talus: 38, iterations: 6 },
    ],
  },
  tile: 32,
  collision: false,
  layers: [
    // Scrub on the lower, gentler flanks.
    {
      albedo: tex("aerial_grass_rock_diff_1k"),
      normal: tex("aerial_grass_rock_nor_gl_1k"),
      color: [0.46, 0.6, 0.36],
      roughness: 0.94,
      tile: 9,
      antiTiling: 0.7,
      macroTint: 0.55,
      surfaceOnly: true,
      // A layer without a rule weighs 1 everywhere and would mix a third of scrub into the lava above it.
      slope: [0, 27],
      slopeFade: 8,
      altitude: [-10, 19],
      altitudeFade: 10,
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
      slope: [22, 90],
      slopeFade: 8,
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
      altitude: [20, 80],
      altitudeFade: 12,
    },
  ],
});
