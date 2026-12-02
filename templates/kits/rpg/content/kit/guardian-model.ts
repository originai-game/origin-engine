import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "stone", input: { kind: "material", desc: { color: [0.78, 0.26, 0.26], roughness: 0.65 } } },
      { name: "core", input: { kind: "material", desc: { color: [1.0, 0.68, 0.2], roughness: 0.35 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            geometry: { kind: "boxGeometry", desc: { width: 1.0, height: 1.45, depth: 1.0 } },
            placements: [{ transform: { position: [0, 0.725, 0] } }],
          },
        },
      },
      {
        name: "eye",
        input: {
          kind: "part",
          desc: {
            material: "core",
            geometry: { kind: "boxGeometry", desc: { width: 0.48, height: 0.24, depth: 0.2 } },
            placements: [{ transform: { position: [0, 1.05, 0.48] } }],
          },
        },
      },
    ],
  },
});
