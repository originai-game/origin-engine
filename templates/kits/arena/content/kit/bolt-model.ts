import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "shaft", input: { kind: "material", desc: { color: [0.88, 0.72, 0.28], roughness: 0.35, metalness: 0.45 } } },
      { name: "tip", input: { kind: "material", desc: { color: [1.0, 0.38, 0.18], roughness: 0.25 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "shaft",
            geometry: { kind: "boxGeometry", desc: { width: 0.1, height: 0.1, depth: 0.7 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "tip",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.18, depth: 0.22 } },
            placements: [{ transform: { position: [0, 0, -0.38] } }],
          },
        },
      },
    ],
  },
});
