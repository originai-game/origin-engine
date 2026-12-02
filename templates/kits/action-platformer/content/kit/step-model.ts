import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "stone", input: { kind: "material", desc: { color: [0.46, 0.54, 0.62], roughness: 0.84 } } },
      { name: "cap", input: { kind: "material", desc: { color: [0.3, 0.74, 0.62], roughness: 0.65 } } },
      {
        name: "slab",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            geometry: { kind: "boxGeometry", desc: { width: 1.5, height: 0.3, depth: 3.2 } },
            placements: [{ transform: { position: [0, -0.04, 0] } }],
          },
        },
      },
      {
        name: "top",
        input: {
          kind: "part",
          desc: {
            material: "cap",
            geometry: { kind: "boxGeometry", desc: { width: 1.54, height: 0.1, depth: 3.24 } },
            placements: [{ transform: { position: [0, 0.14, 0] } }],
          },
        },
      },
    ],
  },
});
