import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "tunic", input: { kind: "material", desc: { color: [0.18, 0.72, 0.92], roughness: 0.52 } } },
      { name: "scarf", input: { kind: "material", desc: { color: [0.98, 0.78, 0.24], roughness: 0.5 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "tunic",
            geometry: { kind: "boxGeometry", desc: { width: 0.5, height: 0.58, depth: 0.38 } },
            placements: [{ transform: { position: [0, 0.04, 0] } }],
          },
        },
      },
      {
        name: "legs",
        input: {
          kind: "part",
          desc: {
            material: "tunic",
            geometry: { kind: "boxGeometry", desc: { width: 0.2, height: 0.4, depth: 0.28 } },
            placements: [
              { transform: { position: [-0.14, -0.425, 0] } },
              { transform: { position: [0.14, -0.425, 0] } },
            ],
          },
        },
      },
      {
        name: "arms",
        input: {
          kind: "part",
          desc: {
            material: "tunic",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.5, depth: 0.2 } },
            placements: [
              { transform: { position: [-0.33, 0.02, 0] } },
              { transform: { position: [0.33, 0.02, 0] } },
            ],
          },
        },
      },
      {
        name: "collar",
        input: {
          kind: "part",
          desc: {
            material: "scarf",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.12, depth: 0.42 } },
            placements: [{ transform: { position: [0, 0.37, 0] } }],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "scarf",
            geometry: { kind: "boxGeometry", desc: { width: 0.34, height: 0.34, depth: 0.34 } },
            placements: [{ transform: { position: [0, 0.57, 0] } }],
          },
        },
      },
    ],
  },
});
