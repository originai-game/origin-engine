import { file } from "@origingame/engine/author";

// Arrow Watchtower: tall stone & timber turret with royal-blue pyramid roof and ballista arms.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "stone-mat", input: { kind: "material", desc: { color: [0.80, 0.81, 0.84], roughness: 0.72 } } },
      { name: "wood-mat", input: { kind: "material", desc: { color: [0.58, 0.40, 0.24], roughness: 0.8 } } },
      { name: "roof-mat", input: { kind: "material", desc: { color: [0.16, 0.48, 0.88], roughness: 0.5 } } },
      { name: "gold-mat", input: { kind: "material", desc: { color: [0.96, 0.78, 0.24], roughness: 0.32 } } },

      {
        name: "base",
        input: {
          kind: "part",
          desc: {
            material: "stone-mat",
            geometry: { kind: "boxGeometry", desc: { width: 1.12, height: 0.45, depth: 1.12 } },
            placements: [{ transform: { position: [0, 0.225, 0] } }],
          },
        },
      },
      {
        name: "shaft",
        input: {
          kind: "part",
          desc: {
            material: "stone-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.84, height: 1.15, depth: 0.84 } },
            placements: [{ transform: { position: [0, 1.02, 0] } }],
          },
        },
      },
      {
        name: "deck",
        input: {
          kind: "part",
          desc: {
            material: "wood-mat",
            geometry: { kind: "boxGeometry", desc: { width: 1.18, height: 0.2, depth: 1.18 } },
            placements: [{ transform: { position: [0, 1.66, 0] } }],
          },
        },
      },
      {
        name: "roof",
        input: {
          kind: "part",
          desc: {
            material: "roof-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.06, radiusBottom: 0.86, height: 0.78, radialSegments: 4 } },
            placements: [{ transform: { position: [0, 2.25, 0] } }],
          },
        },
      },
      {
        name: "ballista-rail",
        input: {
          kind: "part",
          desc: {
            material: "gold-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.14, depth: 0.92 } },
            placements: [{ transform: { position: [0, 1.84, -0.32] } }],
          },
        },
      },
      {
        name: "ballista-bow",
        input: {
          kind: "part",
          desc: {
            material: "gold-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.96, height: 0.1, depth: 0.14 } },
            placements: [{ transform: { position: [0, 1.84, -0.58] } }],
          },
        },
      },
    ],
  },
});
