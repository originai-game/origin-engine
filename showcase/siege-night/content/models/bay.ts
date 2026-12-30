import { file } from "@origingame/engine/author";
import { COURSE, masonry } from "../../lib/masonry.ts";
import { bayBoxes } from "../../lib/plan.ts";

// A bay of the curtain wall, cut along its bond: stones 0.8 m long in 0.4 m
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
      style: "brick", brick: [0.8, COURSE], chunks: 170, seed: 4, children: 6,
      anchor: { kind: "supports", bottom: true, ends: true },
      interior: { map: "assets/textures/rock-diff.jpg", normalMap: "assets/textures/rock-nor.png", normalScale: 0.8, color: [0.75, 0.68, 0.6], roughness: 1 }, interiorScale: 1.1, mortar: { color: [0.3, 0.28, 0.25], roughness: 1 },
    },
    options: { streamTextures: true },
  },
});
