import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "base", input: { kind: "material", desc: { color: [0.14, 0.2, 0.28], roughness: 0.6 } } },
      { name: "armor", input: { kind: "material", desc: { color: [0.22, 0.56, 0.88], roughness: 0.45, metalness: 0.35 } } },
      { name: "gold", input: { kind: "material", desc: { color: [0.94, 0.78, 0.3], roughness: 0.3, metalness: 0.75 } } },
      { name: "steel", input: { kind: "material", desc: { color: [0.85, 0.9, 0.96], roughness: 0.25, metalness: 0.8 } } },
      { name: "cloak", input: { kind: "material", desc: { color: [0.16, 0.3, 0.54], roughness: 0.75 } } },
      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "base",
            geometry: { kind: "boxGeometry", desc: { width: 1.25, height: 0.16, depth: 1.25 } },
            placements: [{ transform: { position: [0, 0.08, 0] } }],
          },
        },
      },
      {
        name: "torso",
        input: {
          kind: "part",
          desc: {
            material: "armor",
            geometry: { kind: "boxGeometry", desc: { width: 0.62, height: 0.92, depth: 0.68 } },
            placements: [{ transform: { position: [0, 0.68, 0] } }],
          },
        },
      },
      {
        name: "cape",
        input: {
          kind: "part",
          desc: {
            material: "cloak",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.86, depth: 0.62 } },
            placements: [{ transform: { position: [-0.36, 0.64, 0] } }],
          },
        },
      },
      {
        name: "pauldrons",
        input: {
          kind: "part",
          desc: {
            material: "gold",
            geometry: { kind: "boxGeometry", desc: { width: 0.52, height: 0.22, depth: 0.92 } },
            placements: [{ transform: { position: [0, 1.06, 0] } }],
          },
        },
      },
      {
        name: "helm",
        input: {
          kind: "part",
          desc: {
            material: "steel",
            geometry: { kind: "boxGeometry", desc: { width: 0.44, height: 0.44, depth: 0.44 } },
            placements: [{ transform: { position: [0.02, 1.38, 0] } }],
          },
        },
      },
      {
        name: "crest",
        input: {
          kind: "part",
          desc: {
            material: "gold",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 0.18, depth: 0.12 } },
            placements: [{ transform: { position: [-0.04, 1.66, 0] } }],
          },
        },
      },
      {
        name: "shield",
        input: {
          kind: "part",
          desc: {
            material: "gold",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.72, depth: 0.54 } },
            placements: [{ transform: { position: [0.36, 0.72, 0.34] } }],
          },
        },
      },
      {
        name: "blade",
        input: {
          kind: "part",
          desc: {
            material: "steel",
            geometry: { kind: "boxGeometry", desc: { width: 0.95, height: 0.14, depth: 0.1 } },
            placements: [{ transform: { position: [0.58, 0.82, -0.36] } }],
          },
        },
      },
    ],
  },
});
