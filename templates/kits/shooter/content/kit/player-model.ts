import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "suit", input: { kind: "material", desc: { color: [0.22, 0.68, 0.86], roughness: 0.55 } } },
      { name: "visor", input: { kind: "material", desc: { color: [0.95, 0.82, 0.32], roughness: 0.3, metalness: 0.4 } } },
      { name: "rifle", input: { kind: "material", desc: { color: [0.24, 0.28, 0.34], roughness: 0.4, metalness: 0.5 } } },
      {
        name: "torso",
        input: {
          kind: "part",
          desc: {
            material: "suit",
            geometry: { kind: "boxGeometry", desc: { width: 0.68, height: 1.0, depth: 0.48 } },
            placements: [{ transform: { position: [0, -0.05, 0] } }],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "visor",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.42, depth: 0.42 } },
            placements: [{ transform: { position: [0, 0.66, 0] } }],
          },
        },
      },
      {
        name: "barrel",
        input: {
          kind: "part",
          desc: {
            material: "rifle",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.16, depth: 0.8 } },
            placements: [{ transform: { position: [0.32, 0.2, -0.55] } }],
          },
        },
      },
    ],
  },
});
