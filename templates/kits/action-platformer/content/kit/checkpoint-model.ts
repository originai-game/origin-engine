import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "post", input: { kind: "material", desc: { color: [0.76, 0.82, 0.88], roughness: 0.45, metalness: 0.4 } } },
      { name: "banner", input: { kind: "material", desc: { color: [0.24, 0.62, 0.84], roughness: 0.5 } } },
      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "post",
            geometry: { kind: "boxGeometry", desc: { width: 0.64, height: 0.16, depth: 0.64 } },
            placements: [{ transform: { position: [0, 0.08, 0] } }],
          },
        },
      },
      {
        name: "pole",
        input: {
          kind: "part",
          desc: {
            material: "post",
            geometry: { kind: "boxGeometry", desc: { width: 0.12, height: 1.5, depth: 0.12 } },
            placements: [{ transform: { position: [0, 0.85, 0] } }],
          },
        },
      },
      {
        name: "flag",
        input: {
          kind: "part",
          desc: {
            material: "banner",
            geometry: { kind: "boxGeometry", desc: { width: 0.58, height: 0.36, depth: 0.08 } },
            placements: [{ transform: { position: [0.32, 1.32, 0] } }],
          },
        },
      },
    ],
  },
});
