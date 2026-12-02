import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "body",
        input: {
          kind: "material",
          desc: { color: [0.84, 0.24, 0.72], emissive: [0.22, 0.05, 0.20], roughness: 0.35, metalness: 0.25 },
        },
      },
      {
        name: "pole",
        input: {
          kind: "material",
          desc: { color: [0.92, 0.95, 0.99], emissive: [0.12, 0.14, 0.22], roughness: 0.25, metalness: 0.5 },
        },
      },
      {
        name: "bridge",
        input: {
          kind: "part",
          desc: {
            material: "body",
            geometry: { kind: "boxGeometry", desc: { width: 0.62, height: 0.20, depth: 0.22 } },
            placements: [{ transform: { position: [0, -0.24, 0] } }],
          },
        },
      },
      {
        name: "arms",
        input: {
          kind: "part",
          desc: {
            material: "body",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.44, depth: 0.22 } },
            placements: [
              { transform: { position: [-0.22, 0.04, 0] } },
              { transform: { position: [0.22, 0.04, 0] } },
            ],
          },
        },
      },
      {
        name: "tips",
        input: {
          kind: "part",
          desc: {
            material: "pole",
            geometry: { kind: "boxGeometry", desc: { width: 0.19, height: 0.14, depth: 0.23 } },
            placements: [
              { transform: { position: [-0.22, 0.30, 0] } },
              { transform: { position: [0.22, 0.30, 0] } },
            ],
          },
        },
      },
    ],
  },
});
