import { file } from "@origingame/engine/author";

// Rolling ground with a village laid on it: one site, roads to two given
// places, plots along them. The plots keep their slope (level false), so
// each building's foundation meets it.
export default file.terrain({
  generate: {
    size: { x: 480, y: 480 }, columns: 241, rows: 241, seed: 7,
    noise: { maxHeight: 34, frequency: 1.4, octaves: 5 },
    stages: [
      { kind: "roads",
        points: [{ x: -170, y: -120 }, { x: 160, y: 140 }],
        sites: { count: 1, spacing: 200, least: 0.05, flatness: 50,
          slope: { min: 0, max: 14, fade: 6 }, height: { min: -100, max: 100, fade: 0 },
          water: { min: 0, max: 1e9, fade: 0 } },
        section: { width: 5, shoulder: 1.5, depth: 0.3, cutSlope: 1, fillSlope: 1.5 },
      },
      { kind: "plots", seed: 3, radius: 110, minWidth: 11, maxWidth: 16, minDepth: 15,
        maxDepth: 22, setback: 6, gap: 3, slope: 16, level: false },
    ],
  },
  tile: 120,
  layers: [
    { color: [0.2, 0.25, 0.11], roughness: 0.95, tile: 8 },
    { color: [0.33, 0.3, 0.25], roughness: 0.9, tile: 6 },
    { color: [0.24, 0.27, 0.13], roughness: 0.95, tile: 8 },
  ],
});
