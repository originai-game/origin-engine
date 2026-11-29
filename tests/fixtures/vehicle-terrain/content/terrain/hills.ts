import { file } from "@origingame/engine/author";

// Low rolling hills, 160 m square, a sample every 1.25 m; no erosion. Two
// biomes meet on the hillsides: grass in the hollows, dirt on the crests,
// crossing over 1.5 m either side of 3.5 m.
export default file.terrain({
  source: { kind: "noise", columns: 129, rows: 129, height: [0,6], noise: { octaves: 3, frequency: 1.5, gain: 0.4 } },
  seed: 7, size: [160,160],
  process: { biomes: [{ layer: 0, altitude: [-1000,3.5], altitudeFade: 1.5 }, { layer: 1, altitude: [3.5,1000], altitudeFade: 1.5 }] },
  layers: [
    { color: [0.3,0.42,0.2], roughness: 0.95 },
    { color: [0.42,0.33,0.22], roughness: 1 },
  ],
});
