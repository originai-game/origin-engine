import { file, ref } from "@origingame/engine/author";

export default file.scatter({
  kinds: [
    // Lit lamps: prefab entities, each with its light.
    { target: { kind: "prefab", asset: ref("base/prefabs/lamp") }, role: "entity" },
    // Unlit lamps opposite: the model drawn as copies.
    { target: { kind: "model", asset: ref("base/models/lamp") }, distance: 300 },
  ],
  project: ref("base/terrain/land"),
  layers: [],
  roads: {
    materials: ref("base/materials/village"),
    // The verges end at the ground the conform levelled, `depth` (0.05 m)
    // under the road's line, so no edge stands above it.
    strips: [
      { material: "asphalt", profile: [[-2.5, 0.05], [-0.8, 0.07], [0.8, 0.07], [2.5, 0.05]] },
      { material: "gravel", profile: [[2.5, 0.05], [3.1, 0.02], [3.6, -0.05]], mirror: true, on: "ground" },
    ],
    along: [
      { kind: 0, seed: 4, spacing: 40, offsets: [3.9], facing: "inward", on: "ground" },
      { kind: 1, seed: 5, spacing: 40, offsets: [-3.9], facing: "inward", on: "ground" },
    ],
  },
});
