import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "body", input: { kind: "material", desc: { color: [0.88, 0.22, 0.28], roughness: 0.48 } } },
      { name: "trim", input: { kind: "material", desc: { color: [0.95, 0.96, 0.98], roughness: 0.65 } } },
      {
        name: "block",
        input: {
          kind: "part",
          desc: {
            material: "body",
            geometry: { kind: "boxGeometry", desc: { width: 2.0, height: 1.65, depth: 0.52 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
      {
        name: "stripes",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 2.06, height: 0.18, depth: 0.56 } },
            placements: [
              { transform: { position: [0, 0.45, 0] } },
              { transform: { position: [0, -0.35, 0] } },
            ],
          },
        },
      },
    ],
  },
});
