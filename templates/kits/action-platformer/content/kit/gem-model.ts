import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "crystal", input: { kind: "material", desc: { color: [1.0, 0.78, 0.2], roughness: 0.25, metalness: 0.35 } } },
      {
        name: "gem",
        input: {
          kind: "part",
          desc: {
            material: "crystal",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.42, depth: 0.42 } },
            placements: [{ transform: { quaternion: [0.353553, 0.353553, 0.146447, 0.853553] } }],
          },
        },
      },
    ],
  },
});
