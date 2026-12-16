import { file, ref } from "@origingame/engine/author";

// The island's roads as the terrain's roads stage graded them: a cobblestone
// carriageway between weathered stone verges, with lit lantern posts along both
// shoulders.
export default file.scatter({
  kinds: [
    // Lit coastal lantern posts: prefab entities, each with its warm light.
    { target: { kind: "prefab", asset: ref("base/prefabs/lamp") }, role: "entity" },
  ],
  project: ref("base/terrain/island"),
  layers: [],
  roads: {
    materials: ref("base/materials/village"),
    parts: { carriageway: "earth", verge: "gravel" },
    along: [
      { kind: 0, seed: 4, spacing: 24, offsets: [3.9], facing: "inward", on: "ground" },
      { kind: 0, seed: 5, spacing: 24, offsets: [-3.9], facing: "inward", on: "ground" },
    ],
  },
});
