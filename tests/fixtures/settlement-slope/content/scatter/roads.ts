import { file, ref } from "@origingame/engine/author";

export default file.scatter({
  kinds: [{ target: { kind: "model", asset: ref("base/models/lamp") }, distance: 300 }],
  project: ref("base/terrain/land"),
  layers: [],
  roads: {
    materials: ref("base/materials/village"),
    strips: [
      { material: "asphalt", profile: [[-2.5, 0.05], [-0.8, 0.07], [0.8, 0.07], [2.5, 0.05]] },
      { material: "gravel", profile: [[2.5, 0.02], [3.1, 0.01], [3.6, 0]], mirror: true, on: "ground" },
    ],
    along: [{ kind: 0, seed: 4, spacing: 30, offsets: [3.9], facing: "inward", on: "ground" }],
  },
});
