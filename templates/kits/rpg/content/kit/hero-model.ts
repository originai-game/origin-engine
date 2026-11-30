import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "cloak", input: { kind: "material", desc: { color: [0.2, 0.62, 0.86], roughness: 0.6 } } },
      { name: "trim", input: { kind: "material", desc: { color: [0.92, 0.84, 0.64], roughness: 0.45 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "cloak",
            geometry: { kind: "boxGeometry", desc: { width: 0.56, height: 0.95, depth: 0.44 } },
            placements: [{ transform: { position: [0, -0.125, 0] } }],
          },
        },
      },
      {
        name: "boots",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 0.22, height: 0.25, depth: 0.34 } },
            placements: [
              { transform: { position: [-0.15, -0.6, -0.04] } },
              { transform: { position: [0.15, -0.6, -0.04] } },
            ],
          },
        },
      },
      {
        name: "sleeves",
        input: {
          kind: "part",
          desc: {
            material: "cloak",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.56, depth: 0.24 } },
            placements: [
              { transform: { position: [-0.37, 0.04, 0] } },
              { transform: { position: [0.37, 0.04, 0] } },
            ],
          },
        },
      },
      {
        name: "collar",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 0.44, height: 0.12, depth: 0.46 } },
            placements: [{ transform: { position: [0, 0.4, 0] } }],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 0.36, depth: 0.36 } },
            placements: [{ transform: { position: [0, 0.62, 0] } }],
          },
        },
      },
    ],
  },
});
