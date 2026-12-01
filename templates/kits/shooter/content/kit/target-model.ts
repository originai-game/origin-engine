import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "armor", input: { kind: "material", desc: { color: [0.88, 0.22, 0.26], roughness: 0.6 } } },
      { name: "core", input: { kind: "material", desc: { color: [1, 0.72, 0.24], roughness: 0.35 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "armor",
            geometry: { kind: "boxGeometry", desc: { width: 0.9, height: 1.4, depth: 0.9 } },
            placements: [{ transform: { position: [0, 0.7, 0] } }],
          },
        },
      },
      {
        name: "eye",
        input: {
          kind: "part",
          desc: {
            material: "core",
            geometry: { kind: "boxGeometry", desc: { width: 0.45, height: 0.26, depth: 0.16 } },
            placements: [{ transform: { position: [0, 1.0, 0.46] } }],
          },
        },
      },
    ],
  },
});
