import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "stone", input: { kind: "material", desc: { color: [0.38, 0.46, 0.56], roughness: 0.85 } } },
      { name: "stripe", input: { kind: "material", desc: { color: [0.24, 0.72, 0.78], roughness: 0.5 } } },
      {
        name: "pillar",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            geometry: { kind: "boxGeometry", desc: { width: 0.55, height: 3.6, depth: 3.4 } },
          },
        },
      },
      {
        name: "grip",
        input: {
          kind: "part",
          desc: {
            material: "stripe",
            geometry: { kind: "boxGeometry", desc: { width: 0.59, height: 0.16, depth: 3.42 } },
            placements: [
              { transform: { position: [0, -0.9, 0] } },
              { transform: { position: [0, 0, 0] } },
              { transform: { position: [0, 0.9, 0] } },
            ],
          },
        },
      },
    ],
  },
});
