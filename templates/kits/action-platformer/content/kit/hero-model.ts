import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "tunic", input: { kind: "material", desc: { color: [0.18, 0.72, 0.92], roughness: 0.52 } } },
      { name: "scarf", input: { kind: "material", desc: { color: [0.98, 0.78, 0.24], roughness: 0.5 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "tunic",
            geometry: { kind: "boxGeometry", desc: { width: 0.6, height: 0.95, depth: 0.5 } },
            placements: [{ transform: { position: [0, -0.05, 0] } }],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "scarf",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.38, depth: 0.42 } },
            placements: [{ transform: { position: [0, 0.58, 0] } }],
          },
        },
      },
    ],
  },
});
