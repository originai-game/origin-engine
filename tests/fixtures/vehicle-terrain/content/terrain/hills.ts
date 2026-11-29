import { file } from "@origingame/engine/author";

// Low rolling hills, 160 m square, a sample every 1.25 m; no erosion. Two
// biomes meet on the hillsides: grass in the hollows, dirt on the crests,
// crossing over 1.5 m either side of 3.5 m.
export default file.terrain({
  generate: {
    size: { x: 160, y: 160 }, columns: 129, rows: 129, seed: 7,
    noise: { minHeight: 0, maxHeight: 6, octaves: 3, frequency: 1.5, gain: 0.4 },
    stages: [
      { kind: "flow" },
      { kind: "biomes", moisture: { gain: 0.4 }, rules: [{ layer: 0, altitudeMin: -1000, altitudeMax: 3.5, altitudeFade: 1.5 }, { layer: 1, altitudeMin: 3.5, altitudeMax: 1000, altitudeFade: 1.5 }] },
    ],
  },
  layers: [
    { color: [0.3,0.42,0.2], roughness: 0.95 },
    { color: [0.42,0.33,0.22], roughness: 1 },
  ],
});
