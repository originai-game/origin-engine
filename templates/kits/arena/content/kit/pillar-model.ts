import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "marble", input: { kind: "material", desc: { color: [0.8, 0.76, 0.7], roughness: 0.78 } } },
      { name: "plinth", input: { kind: "material", desc: { color: [0.64, 0.6, 0.54], roughness: 0.86 } } },
      { name: "bronze", input: { kind: "material", desc: { color: [0.78, 0.56, 0.24], roughness: 0.38, metalness: 0.55 } } },
      {
        name: "base",
        input: {
          kind: "part",
          desc: {
            material: "plinth",
            geometry: { kind: "boxGeometry", desc: { width: 1.35, height: 0.34, depth: 1.35 } },
            placements: [{ transform: { position: [0, 0.17, 0] } }],
          },
        },
      },
      {
        name: "shaft",
        input: {
          kind: "part",
          desc: {
            material: "marble",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.46, radiusBottom: 0.52, height: 2.3 } },
            placements: [{ transform: { position: [0, 1.48, 0] } }],
          },
        },
      },
      {
        name: "capital",
        input: {
          kind: "part",
          desc: {
            material: "plinth",
            geometry: { kind: "boxGeometry", desc: { width: 1.3, height: 0.26, depth: 1.3 } },
            placements: [{ transform: { position: [0, 2.74, 0] } }],
          },
        },
      },
      {
        name: "brazier",
        input: {
          kind: "part",
          desc: {
            material: "bronze",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.48, radiusBottom: 0.3, height: 0.22 } },
            placements: [{ transform: { position: [0, 2.98, 0] } }],
          },
        },
      },
    ],
  },
});
