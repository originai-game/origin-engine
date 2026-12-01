import { file } from "@origingame/engine/author";

// Beveled stone build foundation pad with brass corner rivets.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "rim-mat", input: { kind: "material", desc: { color: [0.64, 0.67, 0.72], roughness: 0.72 } } },
      { name: "deck-mat", input: { kind: "material", desc: { color: [0.86, 0.88, 0.90], roughness: 0.68 } } },
      { name: "brass-mat", input: { kind: "material", desc: { color: [0.85, 0.70, 0.28], roughness: 0.38 } } },

      {
        name: "outer-bevel",
        input: {
          kind: "part",
          desc: {
            material: "rim-mat",
            geometry: { kind: "boxGeometry", desc: { width: 1.72, height: 0.14, depth: 1.72 } },
            placements: [{ transform: { position: [0, 0.07, 0] } }],
          },
        },
      },
      {
        name: "inner-slab",
        input: {
          kind: "part",
          desc: {
            material: "deck-mat",
            geometry: { kind: "boxGeometry", desc: { width: 1.44, height: 0.08, depth: 1.44 } },
            placements: [{ transform: { position: [0, 0.15, 0] } }],
          },
        },
      },
      {
        name: "corner-pegs",
        input: {
          kind: "part",
          desc: {
            material: "brass-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.07, radiusBottom: 0.08, height: 0.12, radialSegments: 8 } },
            placements: [
              { transform: { position: [-0.66, 0.19, -0.66] } },
              { transform: { position: [0.66, 0.19, -0.66] } },
              { transform: { position: [-0.66, 0.19, 0.66] } },
              { transform: { position: [0.66, 0.19, 0.66] } },
            ],
          },
        },
      },
    ],
  },
});
