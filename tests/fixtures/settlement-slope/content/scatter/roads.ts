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
    parts: { carriageway: "asphalt", verge: "gravel" },
    along: [
      { kind: 0, seed: 4, spacing: 40, offsets: [3.9], facing: "inward", on: "ground" },
      { kind: 1, seed: 5, spacing: 40, offsets: [-3.9], facing: "inward", on: "ground" },
    ],
  },
});
