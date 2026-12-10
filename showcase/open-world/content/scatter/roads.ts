import { file, ref } from "@origingame/engine/author";

// The island's roads as the terrain's roads stage graded them: a packed-earth
// carriageway between gravel verges, lit lamps along one side and unlit ones
// opposite on the shoulder.
export default file.scatter({
  kinds: [
    // Lit lamps: prefab entities, each with its light.
    { target: { kind: "prefab", asset: ref("base/prefabs/lamp") }, role: "entity" },
    // Unlit lamps opposite: the model drawn as copies.
    { target: { kind: "model", asset: ref("base/models/lamp") } },
  ],
  project: ref("base/terrain/island"),
  layers: [],
  roads: {
    materials: ref("base/materials/village"),
    parts: { carriageway: "earth", verge: "gravel" },
    along: [
      { kind: 0, seed: 4, spacing: 24, offsets: [3.9], facing: "inward", on: "ground" },
      { kind: 1, seed: 5, spacing: 24, offsets: [-3.9], facing: "inward", on: "ground" },
    ],
  },
});
