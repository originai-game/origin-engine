import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "glow", input: { kind: "material", desc: { color: [0.24, 0.98, 0.72], emissive: [0.18, 0.9, 0.62], roughness: 0.2 } } },
      {
        name: "orb",
        input: {
          kind: "part",
          desc: {
            material: "glow",
            geometry: { kind: "boxGeometry", desc: { width: 0.34, height: 0.34, depth: 0.34 } },
            placements: [{ transform: { quaternion: [0.353553, 0.353553, 0.146447, 0.853553] } }],
          },
        },
      },
    ],
  },
});
