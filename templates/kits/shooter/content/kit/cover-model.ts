import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "concrete", input: { kind: "material", desc: { color: [0.62, 0.65, 0.7], roughness: 0.85 } } },
      { name: "stripe", input: { kind: "material", desc: { color: [0.9, 0.65, 0.2], roughness: 0.6 } } },
      {
        name: "block",
        input: {
          kind: "part",
          desc: {
            material: "concrete",
            geometry: { kind: "boxGeometry", desc: { width: 2.6, height: 1.3, depth: 0.75 } },
          },
        },
      },
      {
        name: "cap",
        input: {
          kind: "part",
          desc: {
            material: "stripe",
            geometry: { kind: "boxGeometry", desc: { width: 2.64, height: 0.1, depth: 0.78 } },
            placements: [{ transform: { position: [0, 0.62, 0] } }],
          },
        },
      },
    ],
  },
});
