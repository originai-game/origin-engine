import { file } from "@origingame/engine/author";

// A generated island: noise under an island mask, eroded by water and
// slope, a sea level and shore band, rivers carved where drainage gathers,
// and two layers placed by slope (grass on the flats, rock on the cliffs).
export default file.terrain({
  source: {
    kind: "noise", columns: 129, rows: 129, height: [-12, 40],
    noise: { octaves: 5, frequency: 2, gain: 0.5, warp: 0.4 },
    mask: { kind: "island", falloff: 0.6 },
  },
  seed: 11, size: [256, 256],
  process: {
    erosion: { drops: 20000 },
    thermal: { talus: 35, iterations: 8 },
    sea: 0, shore: 6,
    rivers: { threshold: 400, depth: 1.5, width: 3 },
    biomes: [{ layer: 0, slope: [0, 28] }, { layer: 1, slope: [28, 90] }],
  },
  layers: [
    { color: [0.32, 0.45, 0.2], roughness: 0.95 },
    { color: [0.45, 0.43, 0.4], roughness: 0.9, triplanar: true },
  ],
});
