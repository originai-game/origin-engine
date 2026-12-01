import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "frame", input: { kind: "material", desc: { color: [0.95, 0.96, 0.98], roughness: 0.55 } } },
      { name: "emerald", input: { kind: "material", desc: { color: [0.16, 0.80, 0.48], roughness: 0.35 } } },
      { name: "dark", input: { kind: "material", desc: { color: [0.14, 0.18, 0.24], roughness: 0.6 } } },
      {
        name: "pillars",
        input: {
          kind: "part",
          desc: {
            material: "frame",
            geometry: { kind: "boxGeometry", desc: { width: 0.45, height: 3.6, depth: 0.45 } },
            placements: [
              { transform: { position: [-4.35, 1.8, 0] } },
              { transform: { position: [4.35, 1.8, 0] } },
            ],
          },
        },
      },
      {
        name: "banner",
        input: {
          kind: "part",
          desc: {
            material: "emerald",
            geometry: { kind: "boxGeometry", desc: { width: 9.15, height: 0.68, depth: 0.48 } },
            placements: [{ transform: { position: [0, 3.35, 0] } }],
          },
        },
      },
      {
        name: "strip",
        input: {
          kind: "part",
          desc: {
            material: "dark",
            geometry: { kind: "boxGeometry", desc: { width: 8.2, height: 0.04, depth: 0.55 } },
            placements: [{ transform: { position: [0, 0.02, 0] } }],
          },
        },
      },
    ],
  },
});
