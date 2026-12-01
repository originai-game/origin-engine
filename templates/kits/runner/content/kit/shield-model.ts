import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "emerald", input: { kind: "material", desc: { color: [0.18, 0.84, 0.50], roughness: 0.25, metalness: 0.25 } } },
      { name: "rim", input: { kind: "material", desc: { color: [0.96, 0.98, 0.98], roughness: 0.45 } } },
      {
        name: "crest",
        input: {
          kind: "part",
          desc: {
            material: "emerald",
            geometry: { kind: "boxGeometry", desc: { width: 0.56, height: 0.66, depth: 0.18 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
      {
        name: "cross",
        input: {
          kind: "part",
          desc: {
            material: "rim",
            geometry: { kind: "boxGeometry", desc: { width: 0.22, height: 0.44, depth: 0.24 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
    ],
  },
});
