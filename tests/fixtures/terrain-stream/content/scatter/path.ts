import { file, ref } from "@origingame/engine/author";

// The path's bridges: oak boards on a stone deck between ashlar parapets
// a metre high, a chamfered coping over each and a pier every 6 m, as
// solid as the collider the scatter gives it. Metres right of the centre
// line and up from the road's line; a profile that ends where it starts
// is swept as drawn.
const coping: [number, number][] = [
  [-2.0, 0.95], [-2.0, 1.04], [-2.0, 1.04], [-1.95, 1.09], [-1.95, 1.09], [-1.5, 1.09], [-1.5, 1.09],
  [-1.45, 1.04], [-1.45, 1.04], [-1.45, 0.95], [-1.45, 0.95], [-2.0, 0.95],
];
const boards: [number, number][] = [
  [-1.5, 0.12], [1.5, 0.12], [1.5, 0.12], [1.5, 0.04], [1.5, 0.04], [-1.5, 0.04], [-1.5, 0.04], [-1.5, 0.12],
];
export default file.scatter({
  kinds: [
    { target: { kind: "model", asset: ref("base/models/pier") } },
    { target: { kind: "model", asset: ref("base/models/scree-a") }, distance: 250 },
    { target: { kind: "model", asset: ref("base/models/scree-b") }, distance: 250 },
    { target: { kind: "model", asset: ref("base/models/scree-c") }, distance: 250 },
  ],
  project: ref("base/terrain/valley"),
  // Blocks fallen from the cliffs onto their talus aprons (the scree
  // layer 3 the cliffs paint, 1 at a face's foot thinning to the toe),
  // graded as scree sorts by fall: the largest roll out to the toe, small
  // ones stay against the face (minScale at the toe's 0, maxScale at the
  // foot's 1). Off the gentle gravel the same layer paints by the stream.
  layers: [1, 2, 3].map((kind) => ({
    kind,
    seed: 40 + kind,
    radius: 1.3,
    density: [
      { field: "layer3", min: 0.12, max: 1, fade: 0.1 },
      { field: "slope", min: 24, max: 50, fade: 5 },
    ],
    clusterScale: 6,
    clusterThreshold: 0.3,
    align: 0.7,
    minScale: 1.5,
    maxScale: 0.2,
    scaleSkew: 0.4,
    scaleField: "layer3",
    scaleJitter: 0.3,
    tilt: 25,
    sink: 0.3,
  })),
  roads: {
    materials: ref("base/materials/road"),
    strips: [
      { material: "boards", profile: boards, on: "bridge" },
      { material: "ashlar", profile: [[-1.5, 0.04], [1.5, 0.04]], on: "bridge" },
      { material: "ashlar", profile: [[-1.95, 0.95], [-1.5, 0.95], [-1.5, 0.95], [-1.5, 0.12]], mirror: true, on: "bridge" },
      { material: "ashlar", profile: coping, mirror: true, on: "bridge" },
    ],
    along: [{ kind: 0, seed: 1, spacing: 6, offsets: [-1.725, 1.725], on: "bridge" }],
  },
});
