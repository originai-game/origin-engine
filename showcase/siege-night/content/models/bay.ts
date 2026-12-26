import { file } from "@origingame/engine/author";
import { COURSE, masonry } from "../../lib/masonry.ts";
import { bayBoxes } from "../../lib/plan.ts";

// A bay of the curtain wall, cut along its bond: stones 1.2 m long in 0.4 m
// courses, in blocks that come away whole and break into their stones.
const skin = masonry(bayBoxes());

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "ashlar", input: { kind: "material", desc: {
        map: "assets/textures/ashlar-diff.jpg", normalMap: "assets/textures/ashlar-nor.png",
        metalnessMap: "assets/textures/ashlar-arm.jpg", aoMap: "assets/textures/ashlar-arm.jpg", roughness: 1, metalness: 1, stains: 0.5,
      } } },
      { name: "bay", input: { kind: "part", desc: { material: "ashlar", geometry: { kind: "bufferGeometry", desc: skin } } } },
    ],
    fracture: {
      style: "brick", brick: [1.2, COURSE], chunks: 150, seed: 4, children: 6,
      anchor: { kind: "supports", bottom: true, ends: true },
      interior: { color: [0.2, 0.185, 0.165], roughness: 1 }, mortar: { color: [0.3, 0.28, 0.25], roughness: 1 },
    },
    options: { streamTextures: true },
  },
});
