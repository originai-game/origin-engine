import { file, ref } from "@origingame/engine/author";

// The path's bridges: oak boards between ashlar parapets, a pier every 6 m
// under each parapet. The path itself is the valley's graded ground.
export default file.scatter({
  kinds: [
    { target: { kind: "model", asset: ref("base/models/pier") } },
    { target: { kind: "model", asset: ref("base/models/scree-a") }, distance: 250 },
    { target: { kind: "model", asset: ref("base/models/scree-b") }, distance: 250 },
    { target: { kind: "model", asset: ref("base/models/scree-c") }, distance: 250 },
  ],
  project: ref("base/terrain/valley"),
  // Blocks fallen from the cliffs onto their talus aprons (the apron field
  // the cliffs stage made, 1 at a face's foot thinning to the toe), graded
  // as scree sorts by fall: the largest roll out to the toe, small ones stay
  // against the face (minScale at the toe's 0, maxScale at the foot's 1).
  // None within the stream's reach.
  layers: [1, 2, 3].map((kind) => ({
    kind,
    seed: 40 + kind,
    radius: 1.3,
    density: [
      { field: "apron", min: 0.12, max: 1, fade: 0.1 },
      { field: "water", min: 2, max: 1e6, fade: 1 },
    ],
    clusterScale: 6,
    clusterThreshold: 0.3,
    align: 0.7,
    minScale: 1.5,
    maxScale: 0.2,
    scaleSkew: 0.4,
    scaleField: "apron",
    scaleJitter: 0.3,
    tilt: 25,
    sink: 0.3,
  })),
  roads: {
    materials: ref("base/materials/road"),
    parts: { deck: "boards", parapet: "ashlar" },
    along: [{ kind: 0, seed: 1, spacing: 6, offsets: [-1.75, 1.75], on: "bridge" }],
  },
});
