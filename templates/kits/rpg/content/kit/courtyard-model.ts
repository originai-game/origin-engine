import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "meadow", input: { kind: "material", desc: { color: [0.38, 0.58, 0.4], roughness: 0.92 } } },
      { name: "cobble", input: { kind: "material", desc: { color: [0.64, 0.62, 0.56], roughness: 0.88 } } },
      { name: "wall", input: { kind: "material", desc: { color: [0.54, 0.52, 0.48], roughness: 0.85 } } },
      {
        name: "ground",
        input: {
          kind: "part",
          desc: {
            material: "meadow",
            geometry: { kind: "boxGeometry", desc: { width: 22, height: 0.3, depth: 18 } },
            placements: [{ transform: { position: [0, -0.15, 0] } }],
          },
        },
      },
      {
        name: "plaza",
        input: {
          kind: "part",
          desc: {
            material: "cobble",
            geometry: { kind: "boxGeometry", desc: { width: 7, height: 0.05, depth: 6 } },
            placements: [{ transform: { position: [0, 0.025, 2.2] } }],
          },
        },
      },
      {
        name: "border-ns",
        input: {
          kind: "part",
          desc: {
            material: "wall",
            geometry: { kind: "boxGeometry", desc: { width: 22, height: 1.2, depth: 0.5 } },
            placements: [
              { transform: { position: [0, 0.6, -8.8] } },
              { transform: { position: [0, 0.6, 8.8] } },
            ],
          },
        },
      },
      {
        name: "border-ew",
        input: {
          kind: "part",
          desc: {
            material: "wall",
            geometry: { kind: "boxGeometry", desc: { width: 0.5, height: 1.2, depth: 18 } },
            placements: [
              { transform: { position: [-10.8, 0.6, 0] } },
              { transform: { position: [10.8, 0.6, 0] } },
            ],
          },
        },
      },
    ],
  },
});
