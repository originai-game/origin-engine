import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "crimson", input: { kind: "material", desc: { color: [0.82, 0.2, 0.2], roughness: 0.58 } } },
      { name: "iron", input: { kind: "material", desc: { color: [0.28, 0.3, 0.36], roughness: 0.45, metalness: 0.6 } } },
      { name: "ember", input: { kind: "material", desc: { color: [1.0, 0.72, 0.2], roughness: 0.3 } } },
      {
        name: "torso",
        input: {
          kind: "part",
          desc: {
            material: "crimson",
            geometry: { kind: "boxGeometry", desc: { width: 0.68, height: 0.74, depth: 0.46 } },
            placements: [{ transform: { position: [0, 0.88, 0] } }],
          },
        },
      },
      {
        name: "legs",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "boxGeometry", desc: { width: 0.22, height: 0.52, depth: 0.3 } },
            placements: [
              { transform: { position: [-0.17, 0.26, 0] } },
              { transform: { position: [0.17, 0.26, 0] } },
            ],
          },
        },
      },
      {
        name: "pauldrons",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "boxGeometry", desc: { width: 0.26, height: 0.26, depth: 0.36 } },
            placements: [
              { transform: { position: [-0.44, 1.14, 0] } },
              { transform: { position: [0.44, 1.14, 0] } },
            ],
          },
        },
      },
      {
        name: "helm",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "boxGeometry", desc: { width: 0.4, height: 0.4, depth: 0.4 } },
            placements: [{ transform: { position: [0, 1.44, 0] } }],
          },
        },
      },
      {
        name: "visor",
        input: {
          kind: "part",
          desc: {
            material: "ember",
            geometry: { kind: "boxGeometry", desc: { width: 0.32, height: 0.14, depth: 0.12 } },
            placements: [{ transform: { position: [0, 1.44, 0.2] } }],
          },
        },
      },
      {
        name: "axe",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.44, depth: 0.74 } },
            placements: [{ transform: { position: [0.46, 0.9, 0.42] } }],
          },
        },
      },
    ],
  },
});
