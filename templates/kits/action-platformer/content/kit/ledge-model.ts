import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "stone", input: { kind: "material", desc: { color: [0.5, 0.56, 0.62], roughness: 0.88 } } },
      { name: "top", input: { kind: "material", desc: { color: [0.34, 0.68, 0.48], roughness: 0.78 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            geometry: { kind: "boxGeometry", desc: { width: 4.2, height: 0.7, depth: 2.8 } },
            placements: [{ transform: { position: [0, -0.05, 0] } }],
          },
        },
      },
      {
        name: "cap",
        input: {
          kind: "part",
          desc: {
            material: "top",
            geometry: { kind: "boxGeometry", desc: { width: 4.26, height: 0.14, depth: 2.86 } },
            placements: [{ transform: { position: [0, 0.34, 0] } }],
          },
        },
      },
    ],
  },
});
