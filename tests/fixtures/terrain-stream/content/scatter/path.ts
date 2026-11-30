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
  kinds: [{ target: { kind: "model", asset: ref("base/models/pier") } }],
  project: ref("base/terrain/valley"),
  layers: [],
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
