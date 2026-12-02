import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "base", input: { kind: "material", desc: { color: [0.22, 0.26, 0.32], roughness: 0.72, metalness: 0.45 } } },
      { name: "tip", input: { kind: "material", desc: { color: [0.94, 0.24, 0.28], roughness: 0.35, metalness: 0.25 } } },
      {
        name: "plate",
        input: {
          kind: "part",
          desc: {
            material: "base",
            geometry: { kind: "boxGeometry", desc: { width: 0.94, height: 0.08, depth: 2.6 } },
            placements: [{ transform: { position: [0, -0.1, 0] } }],
          },
        },
      },
      {
        name: "teeth",
        input: {
          kind: "part",
          desc: {
            material: "tip",
            geometry: { kind: "coneGeometry", desc: { radius: 0.14, height: 0.24, radialSegments: 4 } },
            placements: [
              { transform: { position: [-0.3, 0.04, -0.75] } },
              { transform: { position: [0, 0.04, -0.75] } },
              { transform: { position: [0.3, 0.04, -0.75] } },
              { transform: { position: [-0.3, 0.04, 0] } },
              { transform: { position: [0, 0.04, 0] } },
              { transform: { position: [0.3, 0.04, 0] } },
              { transform: { position: [-0.3, 0.04, 0.75] } },
              { transform: { position: [0, 0.04, 0.75] } },
              { transform: { position: [0.3, 0.04, 0.75] } },
            ],
          },
        },
      },
    ],
  },
});
