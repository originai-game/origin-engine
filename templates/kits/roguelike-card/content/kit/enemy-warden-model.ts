import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "base", input: { kind: "material", desc: { color: [0.12, 0.1, 0.14], roughness: 0.55 } } },
      { name: "obsidian", input: { kind: "material", desc: { color: [0.22, 0.16, 0.28], roughness: 0.38, metalness: 0.55 } } },
      { name: "crimson", input: { kind: "material", desc: { color: [0.95, 0.24, 0.24], roughness: 0.24 } } },
      { name: "gold", input: { kind: "material", desc: { color: [0.96, 0.76, 0.24], roughness: 0.28, metalness: 0.78 } } },
      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "base",
            geometry: { kind: "boxGeometry", desc: { width: 1.56, height: 0.2, depth: 1.56 } },
            placements: [{ transform: { position: [0, 0.1, 0] } }],
          },
        },
      },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "obsidian",
            geometry: { kind: "boxGeometry", desc: { width: 0.94, height: 1.32, depth: 1.06 } },
            placements: [{ transform: { position: [0, 0.88, 0] } }],
          },
        },
      },
      {
        name: "core",
        input: {
          kind: "part",
          desc: {
            material: "crimson",
            geometry: { kind: "boxGeometry", desc: { width: 0.22, height: 0.48, depth: 0.44 } },
            placements: [{ transform: { position: [-0.42, 0.96, 0] } }],
          },
        },
      },
      {
        name: "crown",
        input: {
          kind: "part",
          desc: {
            material: "gold",
            geometry: { kind: "boxGeometry", desc: { width: 0.54, height: 0.42, depth: 0.64 } },
            placements: [{ transform: { position: [0, 1.72, 0] } }],
          },
        },
      },
      {
        name: "horns",
        input: {
          kind: "part",
          desc: {
            material: "gold",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.48, depth: 0.18 } },
            placements: [
              { transform: { position: [-0.08, 2.02, -0.34] } },
              { transform: { position: [-0.08, 2.02, 0.34] } },
            ],
          },
        },
      },
      {
        name: "greatsword",
        input: {
          kind: "part",
          desc: {
            material: "crimson",
            geometry: { kind: "boxGeometry", desc: { width: 1.24, height: 0.2, depth: 0.14 } },
            placements: [{ transform: { position: [-0.72, 0.92, 0.56] } }],
          },
        },
      },
    ],
  },
});
