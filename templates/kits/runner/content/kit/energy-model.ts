import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "core", input: { kind: "material", desc: { color: [0.14, 0.86, 0.98], roughness: 0.2, metalness: 0.25 } } },
      { name: "ring", input: { kind: "material", desc: { color: [0.95, 0.98, 1.0], roughness: 0.4 } } },
      {
        name: "prism",
        input: {
          kind: "part",
          desc: {
            material: "core",
            geometry: { kind: "boxGeometry", desc: { width: 0.46, height: 0.46, depth: 0.46 } },
            placements: [{ transform: { quaternion: [0.353553, 0.353553, 0.146447, 0.853553] } }],
          },
        },
      },
      {
        name: "halo",
        input: {
          kind: "part",
          desc: {
            material: "ring",
            geometry: { kind: "boxGeometry", desc: { width: 0.62, height: 0.1, depth: 0.62 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
    ],
  },
});
