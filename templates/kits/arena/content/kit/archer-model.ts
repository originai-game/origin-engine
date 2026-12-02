import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "cloak", input: { kind: "material", desc: { color: [0.16, 0.56, 0.42], roughness: 0.64 } } },
      { name: "brass", input: { kind: "material", desc: { color: [0.84, 0.68, 0.28], roughness: 0.38, metalness: 0.55 } } },
      { name: "wood", input: { kind: "material", desc: { color: [0.54, 0.34, 0.18], roughness: 0.72 } } },
      { name: "fletch", input: { kind: "material", desc: { color: [0.98, 0.82, 0.24], roughness: 0.32 } } },
      {
        name: "tunic",
        input: {
          kind: "part",
          desc: {
            material: "cloak",
            geometry: { kind: "boxGeometry", desc: { width: 0.54, height: 0.72, depth: 0.38 } },
            placements: [{ transform: { position: [0, 0.86, 0] } }],
          },
        },
      },
      {
        name: "legs",
        input: {
          kind: "part",
          desc: {
            material: "wood",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.5, depth: 0.24 } },
            placements: [
              { transform: { position: [-0.14, 0.25, 0] } },
              { transform: { position: [0.14, 0.25, 0] } },
            ],
          },
        },
      },
      {
        name: "hood",
        input: {
          kind: "part",
          desc: {
            material: "cloak",
            geometry: { kind: "boxGeometry", desc: { width: 0.38, height: 0.38, depth: 0.4 } },
            placements: [{ transform: { position: [0, 1.42, -0.02] } }],
          },
        },
      },
      {
        name: "visor",
        input: {
          kind: "part",
          desc: {
            material: "fletch",
            geometry: { kind: "boxGeometry", desc: { width: 0.28, height: 0.12, depth: 0.1 } },
            placements: [{ transform: { position: [0, 1.42, 0.18] } }],
          },
        },
      },
      {
        name: "quiver",
        input: {
          kind: "part",
          desc: {
            material: "brass",
            geometry: { kind: "boxGeometry", desc: { width: 0.2, height: 0.52, depth: 0.18 } },
            placements: [{ transform: { position: [-0.16, 1.02, -0.24] } }],
          },
        },
      },
      {
        name: "bow-limb",
        input: {
          kind: "part",
          desc: {
            material: "wood",
            geometry: { kind: "boxGeometry", desc: { width: 0.1, height: 0.96, depth: 0.16 } },
            placements: [{ transform: { position: [0.36, 0.96, 0.34] } }],
          },
        },
      },
      {
        name: "bow-tips",
        input: {
          kind: "part",
          desc: {
            material: "brass",
            geometry: { kind: "boxGeometry", desc: { width: 0.12, height: 0.14, depth: 0.26 } },
            placements: [
              { transform: { position: [0.36, 1.42, 0.24] } },
              { transform: { position: [0.36, 0.5, 0.24] } },
            ],
          },
        },
      },
    ],
  },
});
