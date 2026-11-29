import { file, ref } from "@origingame/engine/author";

// The path's bridges: a timber deck between stone kerbs, as solid as the
// collider the scatter gives it.
export default file.scatter({
  kinds: [{ target: { kind: "model", asset: ref("base/models/post") } }],
  project: ref("base/terrain/valley"),
  layers: [],
  roads: {
    materials: ref("base/materials/road"),
    strips: [
      { material: "deck", profile: [[-1.5, 0.12], [1.5, 0.12]], on: "bridge" },
      { material: "kerb", profile: [[-1.8, 0.45], [-1.5, 0.45], [-1.5, 0.12]], mirror: true, on: "bridge" },
    ],
    along: [{ kind: 0, seed: 1, spacing: 3, offsets: [-1.65, 1.65], on: "bridge" }],
  },
});
