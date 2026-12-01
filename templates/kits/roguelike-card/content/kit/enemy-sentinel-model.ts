import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "base", input: { kind: "material", desc: { color: [0.22, 0.14, 0.14], roughness: 0.65 } } },
      { name: "bronze", input: { kind: "material", desc: { color: [0.76, 0.32, 0.24], roughness: 0.5, metalness: 0.45 } } },
      { name: "iron", input: { kind: "material", desc: { color: [0.36, 0.38, 0.44], roughness: 0.4, metalness: 0.65 } } },
      { name: "core", input: { kind: "material", desc: { color: [1.0, 0.72, 0.2], roughness: 0.22 } } },
      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "base",
            geometry: { kind: "boxGeometry", desc: { width: 1.32, height: 0.16, depth: 1.32 } },
            placements: [{ transform: { position: [0, 0.08, 0] } }],
          },
        },
      },
      {
        name: "chassis",
        input: {
          kind: "part",
          desc: {
            material: "bronze",
            geometry: { kind: "boxGeometry", desc: { width: 0.78, height: 1.06, depth: 0.86 } },
            placements: [{ transform: { position: [0, 0.74, 0] } }],
          },
        },
      },
      {
        name: "eye",
        input: {
          kind: "part",
          desc: {
            material: "core",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.22, depth: 0.46 } },
            placements: [{ transform: { position: [-0.36, 1.02, 0] } }],
          },
        },
      },
      {
        name: "crest",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "boxGeometry", desc: { width: 0.66, height: 0.26, depth: 0.72 } },
            placements: [{ transform: { position: [0, 1.38, 0] } }],
          },
        },
      },
      {
        name: "hammer",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 0.56, depth: 0.34 } },
            placements: [{ transform: { position: [-0.52, 0.84, 0.48] } }],
          },
        },
      },
    ],
  },
});
