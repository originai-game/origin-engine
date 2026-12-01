import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "base", input: { kind: "material", desc: { color: [0.16, 0.2, 0.16], roughness: 0.65 } } },
      { name: "robe", input: { kind: "material", desc: { color: [0.46, 0.2, 0.58], roughness: 0.68 } } },
      { name: "trim", input: { kind: "material", desc: { color: [0.22, 0.78, 0.42], roughness: 0.38 } } },
      { name: "vial", input: { kind: "material", desc: { color: [0.42, 0.96, 0.36], roughness: 0.2 } } },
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
        name: "cloak",
        input: {
          kind: "part",
          desc: {
            material: "robe",
            geometry: { kind: "boxGeometry", desc: { width: 0.68, height: 1.12, depth: 0.74 } },
            placements: [{ transform: { position: [0, 0.76, 0] } }],
          },
        },
      },
      {
        name: "mantle",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 0.56, height: 0.2, depth: 0.96 } },
            placements: [{ transform: { position: [0, 1.18, 0] } }],
          },
        },
      },
      {
        name: "hood",
        input: {
          kind: "part",
          desc: {
            material: "robe",
            geometry: { kind: "boxGeometry", desc: { width: 0.46, height: 0.46, depth: 0.46 } },
            placements: [{ transform: { position: [-0.04, 1.48, 0] } }],
          },
        },
      },
      {
        name: "staff",
        input: {
          kind: "part",
          desc: {
            material: "vial",
            geometry: { kind: "boxGeometry", desc: { width: 0.24, height: 1.32, depth: 0.24 } },
            placements: [{ transform: { position: [-0.46, 0.92, -0.42] } }],
          },
        },
      },
    ],
  },
});
