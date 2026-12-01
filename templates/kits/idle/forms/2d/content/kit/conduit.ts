import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "conduit",
    components: {
      "og.Sprite": { width: 0.92, height: 0.92, color: [0.22, 0.20, 0.34], layer: 1 },
    },
    children: [
      {
        name: "trim",
        components: {
          "og.Transform": { position: [0, 0, 0.01] },
          "og.Sprite": { width: 0.74, height: 0.74, color: [0.88, 0.72, 0.30], layer: 2 },
        },
      },
      {
        name: "orb",
        components: {
          "og.Transform": { position: [0, 0, 0.03], quaternion: [0, 0, 0.382683, 0.92388] },
          "og.Sprite": { width: 0.58, height: 0.58, color: [0.64, 0.42, 1.0], layer: 3 },
        },
        children: [
          {
            name: "core",
            components: {
              "og.Transform": { position: [0, 0, 0.01] },
              "og.Sprite": { width: 0.28, height: 0.28, color: [0.34, 0.96, 1.0], layer: 4 },
            },
          },
        ],
      },
    ],
  },
});
