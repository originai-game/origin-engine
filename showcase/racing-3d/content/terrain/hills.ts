import { file } from "@origingame/engine/author";

// Low rolling hills, 160 m square, a sample every 1.25 m; no erosion. Two
// biomes meet on the hillsides: grass in the hollows, dirt on the crests,
// crossing over 1.5 m either side of 3.5 m. A third layer, gravel, follows
// no rule: the circuit's road is painted with it (src/course.ts).
export default file.terrain({
  generate: {
    size: { x: 160, y: 160 }, columns: 129, rows: 129, seed: 7,
    noise: { minHeight: 0, maxHeight: 6, octaves: 3, frequency: 1.5, gain: 0.4 },
    stages: [
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "height", min: -1000, max: 3.5, fade: 1.5 }] },
        { layer: 1, bands: [{ input: "height", min: 3.5, max: 1000, fade: 1.5 }] },
      ] },
    ],
  },
  layers: [
    { color: [0.08, 0.12, 0.045], roughness: 0.95 },
    { color: [0.16, 0.12, 0.08], roughness: 1 },
    { color: [0.3, 0.29, 0.27], roughness: 0.85 },
  ],
});
