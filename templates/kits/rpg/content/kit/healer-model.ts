import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "robe", input: { kind: "material", desc: { color: [0.94, 0.74, 0.24], roughness: 0.65 } } },
      { name: "hood", input: { kind: "material", desc: { color: [0.96, 0.92, 0.82], roughness: 0.5 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "robe",
            geometry: { kind: "boxGeometry", desc: { width: 0.68, height: 1.05, depth: 0.56 } },
            placements: [{ transform: { position: [0, -0.05, 0] } }],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "hood",
            geometry: { kind: "boxGeometry", desc: { width: 0.44, height: 0.42, depth: 0.44 } },
            placements: [{ transform: { position: [0, 0.66, 0] } }],
          },
        },
      },
    ],
  },
});
