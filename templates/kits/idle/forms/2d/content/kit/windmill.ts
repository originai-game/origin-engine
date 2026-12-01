import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "windmill",
    components: {
      "og.Sprite": { width: 0.86, height: 0.86, color: [0.74, 0.72, 0.66], layer: 1 },
    },
    children: [
      {
        name: "roof",
        components: {
          "og.Transform": { position: [0, 0, 0.01] },
          "og.Sprite": { width: 0.54, height: 0.54, color: [0.16, 0.56, 0.78], layer: 2 },
        },
      },
      {
        name: "rotor",
        components: {
          "og.Transform": { position: [0, 0, 0.03] },
          "og.Sprite": { width: 1.48, height: 0.18, color: [0.74, 0.95, 1.0], layer: 3 },
        },
        children: [
          {
            name: "blade-v",
            components: {
              "og.Transform": { position: [0, 0, 0] },
              "og.Sprite": { width: 0.18, height: 1.48, color: [0.74, 0.95, 1.0], layer: 3 },
            },
          },
          {
            name: "hub",
            components: {
              "og.Transform": { position: [0, 0, 0.01] },
              "og.Sprite": { width: 0.24, height: 0.24, color: [0.92, 0.72, 0.28], layer: 4 },
            },
          },
        ],
      },
    ],
  },
});
