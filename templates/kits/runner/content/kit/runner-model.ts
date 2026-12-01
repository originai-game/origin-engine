import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "suit", input: { kind: "material", desc: { color: [0.16, 0.54, 0.92], roughness: 0.48 } } },
      { name: "trim", input: { kind: "material", desc: { color: [0.94, 0.95, 0.98], roughness: 0.55 } } },
      { name: "accent", input: { kind: "material", desc: { color: [0.98, 0.78, 0.22], roughness: 0.4 } } },
      { name: "visor", input: { kind: "material", desc: { color: [0.12, 0.18, 0.28], roughness: 0.25 } } },
      {
        name: "torso",
        input: {
          kind: "part",
          desc: {
            material: "suit",
            geometry: { kind: "boxGeometry", desc: { width: 0.48, height: 0.52, depth: 0.34 } },
            placements: [{ transform: { position: [0, 0.04, 0] } }],
          },
        },
      },
      {
        name: "pack",
        input: {
          kind: "part",
          desc: {
            material: "accent",
            geometry: { kind: "boxGeometry", desc: { width: 0.32, height: 0.34, depth: 0.16 } },
            placements: [{ transform: { position: [0, 0.06, 0.22] } }],
          },
        },
      },
      {
        name: "legs",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.38, depth: 0.24 } },
            placements: [
              { transform: { position: [-0.14, -0.39, -0.04] } },
              { transform: { position: [0.14, -0.39, 0.06] } },
            ],
          },
        },
      },
      {
        name: "arms",
        input: {
          kind: "part",
          desc: {
            material: "suit",
            geometry: { kind: "boxGeometry", desc: { width: 0.14, height: 0.42, depth: 0.18 } },
            placements: [
              { transform: { position: [-0.32, 0.02, 0.04] } },
              { transform: { position: [0.32, 0.02, -0.04] } },
            ],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 0.34, height: 0.32, depth: 0.34 } },
            placements: [{ transform: { position: [0, 0.44, -0.02] } }],
          },
        },
      },
      {
        name: "goggles",
        input: {
          kind: "part",
          desc: {
            material: "visor",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 0.12, depth: 0.16 } },
            placements: [{ transform: { position: [0, 0.46, -0.14] } }],
          },
        },
      },
    ],
  },
});
