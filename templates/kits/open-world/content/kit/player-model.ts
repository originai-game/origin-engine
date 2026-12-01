import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "cloak", input: { kind: "material", desc: { color: [0.16, 0.58, 0.68], roughness: 0.58 } } },
      { name: "pack", input: { kind: "material", desc: { color: [0.56, 0.36, 0.2], roughness: 0.78 } } },
      { name: "trim", input: { kind: "material", desc: { color: [0.94, 0.84, 0.6], roughness: 0.42 } } },
      {
        name: "torso",
        input: {
          kind: "part",
          desc: {
            material: "cloak",
            geometry: { kind: "boxGeometry", desc: { width: 0.54, height: 0.92, depth: 0.42 } },
            placements: [{ transform: { position: [0, -0.1, 0] } }],
          },
        },
      },
      {
        name: "satchel",
        input: {
          kind: "part",
          desc: {
            material: "pack",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.54, depth: 0.22 } },
            placements: [{ transform: { position: [0, -0.02, 0.28] } }],
          },
        },
      },
      {
        name: "boots",
        input: {
          kind: "part",
          desc: {
            material: "pack",
            geometry: { kind: "boxGeometry", desc: { width: 0.2, height: 0.26, depth: 0.32 } },
            placements: [
              { transform: { position: [-0.14, -0.6, -0.04] } },
              { transform: { position: [0.14, -0.6, -0.04] } },
            ],
          },
        },
      },
      {
        name: "arms",
        input: {
          kind: "part",
          desc: {
            material: "cloak",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.56, depth: 0.22 } },
            placements: [
              { transform: { position: [-0.36, 0.04, 0] } },
              { transform: { position: [0.36, 0.04, 0] } },
            ],
          },
        },
      },
      {
        name: "scarf",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 0.46, height: 0.14, depth: 0.46 } },
            placements: [{ transform: { position: [0, 0.38, 0] } }],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.22, widthSegments: 10, heightSegments: 8 } },
            placements: [{ transform: { position: [0, 0.62, 0] } }],
          },
        },
      },
    ],
  },
});
