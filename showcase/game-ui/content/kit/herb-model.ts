import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "leaf", input: { kind: "material", desc: { color: [0.22, 0.86, 0.48], roughness: 0.45 } } },
      { name: "bloom", input: { kind: "material", desc: { color: [0.85, 0.96, 1.0], roughness: 0.25 } } },
      {
        name: "tuft",
        input: {
          kind: "part",
          desc: {
            material: "leaf",
            geometry: { kind: "boxGeometry", desc: { width: 0.45, height: 0.35, depth: 0.45 } },
          },
        },
      },
      {
        name: "flower",
        input: {
          kind: "part",
          desc: {
            material: "bloom",
            geometry: { kind: "boxGeometry", desc: { width: 0.24, height: 0.28, depth: 0.24 } },
            placements: [{ transform: { position: [0, 0.26, 0] } }],
          },
        },
      },
    ],
  },
});
