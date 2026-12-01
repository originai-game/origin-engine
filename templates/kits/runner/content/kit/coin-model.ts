import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "gold", input: { kind: "material", desc: { color: [1.0, 0.80, 0.18], roughness: 0.24, metalness: 0.35 } } },
      {
        name: "coin",
        input: {
          kind: "part",
          desc: {
            material: "gold",
            geometry: { kind: "boxGeometry", desc: { width: 0.44, height: 0.44, depth: 0.18 } },
            placements: [{ transform: { quaternion: [0, 0, 0.382683, 0.92388] } }],
          },
        },
      },
    ],
  },
});
