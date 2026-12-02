import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "obsidian", input: { kind: "material", desc: { color: [0.22, 0.2, 0.26], roughness: 0.42, metalness: 0.65 } } },
      { name: "bronze", input: { kind: "material", desc: { color: [0.78, 0.5, 0.22], roughness: 0.36, metalness: 0.6 } } },
      { name: "crimson", input: { kind: "material", desc: { color: [0.96, 0.32, 0.16], roughness: 0.28 } } },
      {
        name: "cuirass",
        input: {
          kind: "part",
          desc: {
            material: "obsidian",
            geometry: { kind: "boxGeometry", desc: { width: 0.92, height: 0.88, depth: 0.62 } },
            placements: [{ transform: { position: [0, 0.98, 0] } }],
          },
        },
      },
      {
        name: "legs",
        input: {
          kind: "part",
          desc: {
            material: "obsidian",
            geometry: { kind: "boxGeometry", desc: { width: 0.3, height: 0.56, depth: 0.38 } },
            placements: [
              { transform: { position: [-0.24, 0.28, 0] } },
              { transform: { position: [0.24, 0.28, 0] } },
            ],
          },
        },
      },
      {
        name: "pauldrons",
        input: {
          kind: "part",
          desc: {
            material: "bronze",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 0.36, depth: 0.5 } },
            placements: [
              { transform: { position: [-0.58, 1.24, 0] } },
              { transform: { position: [0.58, 1.24, 0] } },
            ],
          },
        },
      },
      {
        name: "helm",
        input: {
          kind: "part",
          desc: {
            material: "bronze",
            geometry: { kind: "boxGeometry", desc: { width: 0.48, height: 0.44, depth: 0.48 } },
            placements: [{ transform: { position: [0, 1.62, 0.04] } }],
          },
        },
      },
      {
        name: "horns",
        input: {
          kind: "part",
          desc: {
            material: "crimson",
            geometry: { kind: "boxGeometry", desc: { width: 0.14, height: 0.14, depth: 0.46 } },
            placements: [
              { transform: { position: [-0.3, 1.76, 0.24] } },
              { transform: { position: [0.3, 1.76, 0.24] } },
            ],
          },
        },
      },
      {
        name: "ram-shield",
        input: {
          kind: "part",
          desc: {
            material: "bronze",
            geometry: { kind: "boxGeometry", desc: { width: 0.96, height: 0.96, depth: 0.16 } },
            placements: [{ transform: { position: [0, 0.96, 0.44] } }],
          },
        },
      },
      {
        name: "shield-crest",
        input: {
          kind: "part",
          desc: {
            material: "crimson",
            geometry: { kind: "boxGeometry", desc: { width: 0.32, height: 0.32, depth: 0.12 } },
            placements: [{ transform: { position: [0, 0.98, 0.54] } }],
          },
        },
      },
    ],
  },
});
