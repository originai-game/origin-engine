import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "case", input: { kind: "material", desc: { color: [0.92, 0.96, 0.98], roughness: 0.42 } } },
      { name: "cross", input: { kind: "material", desc: { color: [0.16, 0.86, 0.48], roughness: 0.35 } } },
      {
        name: "box",
        input: {
          kind: "part",
          desc: {
            material: "case",
            geometry: { kind: "boxGeometry", desc: { width: 0.54, height: 0.36, depth: 0.54 } },
          },
        },
      },
      {
        name: "emblem-x",
        input: {
          kind: "part",
          desc: {
            material: "cross",
            geometry: { kind: "boxGeometry", desc: { width: 0.32, height: 0.08, depth: 0.11 } },
            placements: [{ transform: { position: [0, 0.2, 0] } }],
          },
        },
      },
      {
        name: "emblem-z",
        input: {
          kind: "part",
          desc: {
            material: "cross",
            geometry: { kind: "boxGeometry", desc: { width: 0.11, height: 0.08, depth: 0.32 } },
            placements: [{ transform: { position: [0, 0.2, 0] } }],
          },
        },
      },
    ],
  },
});
