import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "cloak", input: { kind: "material", desc: { color: [0.2, 0.62, 0.86], roughness: 0.6 } } },
      { name: "trim", input: { kind: "material", desc: { color: [0.92, 0.84, 0.64], roughness: 0.45 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "cloak",
            geometry: { kind: "boxGeometry", desc: { width: 0.64, height: 1.0, depth: 0.52 } },
            placements: [{ transform: { position: [0, -0.05, 0] } }],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "trim",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.4, depth: 0.42 } },
            placements: [{ transform: { position: [0, 0.64, 0] } }],
          },
        },
      },
    ],
  },
});
