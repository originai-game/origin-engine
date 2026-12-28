import { file, ref } from "@origingame/engine/author";

// What stands about the village: a dry stone wall round the front of three
// yards in four, open at the gate, a birch and bushes inside it, and more of
// them wild beyond the plots.
// Layers of one seed and share take the same yards.
const yards = { seed: 8, share: 0.75 };
// One in each yard, `back` metres from the road along its right side.
const planted = (back: number, inset: number) => ({ ...yards, sides: ["right" as const], inset, from: back, to: back });
const wild = [{ kind: "mask", field: "road", within: 3 }, { kind: "mask", field: "plots", threshold: 0.5 }] as const;

export default file.scatter({
  kinds: [
    { target: { kind: "model", asset: ref("base/models/yard-wall") } },
    { target: { kind: "model", asset: ref("base/models/birch") } },
    { target: { kind: "model", asset: ref("base/models/shrub") } },
  ],
  project: ref("base/terrain/village"),
  plots: {
    along: [
      // A panel about every two metres.
      { kind: 0, ...yards, sides: ["front"], spacing: 2, stretch: 2, gate: { width: 3.5, at: 0.53 } },
      { kind: 0, ...yards, sides: ["right"], spacing: 2, stretch: 2, to: 12 },
      { kind: 1, ...planted(14, 1.3) },
      { kind: 2, ...planted(4, 1.2) },
      { kind: 2, ...yards, sides: ["front"], inset: 2, from: 0.5, to: 0.5 },
    ],
  },
  layers: [
    { kind: 1, seed: 3, radius: 7, clusterScale: 45, clusterThreshold: 0.5, footprint: 2, minScale: 0.7, maxScale: 1.3, exclude: wild },
    { kind: 2, seed: 4, radius: 4, clusterScale: 18, clusterThreshold: 0.62, footprint: 0.8, minScale: 0.6, maxScale: 1.2, exclude: wild },
  ],
});
