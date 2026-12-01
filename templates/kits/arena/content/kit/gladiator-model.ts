import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "tunic", input: { kind: "material", desc: { color: [0.16, 0.56, 0.84], roughness: 0.6 } } },
      { name: "bronze", input: { kind: "material", desc: { color: [0.84, 0.66, 0.28], roughness: 0.38, metalness: 0.55 } } },
      { name: "steel", input: { kind: "material", desc: { color: [0.82, 0.86, 0.92], roughness: 0.28, metalness: 0.7 } } },
      { name: "plume", input: { kind: "material", desc: { color: [0.92, 0.24, 0.22], roughness: 0.65 } } },
      {
        name: "cuirass",
        input: {
          kind: "part",
          desc: {
            material: "tunic",
            geometry: { kind: "boxGeometry", desc: { width: 0.58, height: 0.68, depth: 0.4 } },
            placements: [{ transform: { position: [0, 0.08, 0] } }],
          },
        },
      },
      {
        name: "breastplate",
        input: {
          kind: "part",
          desc: {
            material: "bronze",
            geometry: { kind: "boxGeometry", desc: { width: 0.52, height: 0.44, depth: 0.44 } },
            placements: [{ transform: { position: [0, 0.16, 0] } }],
          },
        },
      },
      {
        name: "greaves",
        input: {
          kind: "part",
          desc: {
            material: "bronze",
            geometry: { kind: "boxGeometry", desc: { width: 0.2, height: 0.5, depth: 0.28 } },
            placements: [
              { transform: { position: [-0.15, -0.5, 0] } },
              { transform: { position: [0.15, -0.5, 0] } },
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
            geometry: { kind: "boxGeometry", desc: { width: 0.22, height: 0.22, depth: 0.32 } },
            placements: [
              { transform: { position: [-0.38, 0.32, 0] } },
              { transform: { position: [0.38, 0.32, 0] } },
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
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.44, depth: 0.2 } },
            placements: [
              { transform: { position: [-0.38, 0.04, -0.06] } },
              { transform: { position: [0.38, 0.06, -0.14] } },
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
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 0.36, depth: 0.38 } },
            placements: [{ transform: { position: [0, 0.62, 0] } }],
          },
        },
      },
      {
        name: "crest",
        input: {
          kind: "part",
          desc: {
            material: "plume",
            geometry: { kind: "boxGeometry", desc: { width: 0.1, height: 0.18, depth: 0.46 } },
            placements: [{ transform: { position: [0, 0.88, 0.02] } }],
          },
        },
      },
      {
        name: "gladius",
        input: {
          kind: "part",
          desc: {
            material: "steel",
            geometry: { kind: "boxGeometry", desc: { width: 0.1, height: 0.12, depth: 0.92 } },
            placements: [{ transform: { position: [0.4, 0.08, -0.62] } }],
          },
        },
      },
      {
        name: "buckler",
        input: {
          kind: "part",
          desc: {
            material: "bronze",
            geometry: { kind: "boxGeometry", desc: { width: 0.12, height: 0.56, depth: 0.52 } },
            placements: [{ transform: { position: [-0.48, 0.06, -0.2] } }],
          },
        },
      },
    ],
  },
});
