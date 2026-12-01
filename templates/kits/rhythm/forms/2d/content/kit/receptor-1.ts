import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "receptor-1",
    components: {
      "og.Sprite": { width: 1.44, height: 0.68, color: [0.16, 0.22, 0.32], layer: 2 },
    },
    children: [
      {
        name: "pad",
        components: {
          "og.Transform": { position: [0, 0, 0.05] },
          "og.Sprite": { width: 1.24, height: 0.46, color: [0.22, 0.94, 0.62], layer: 3 },
        },
      },
      {
        name: "center",
        components: {
          "og.Transform": { position: [0, 0, 0.09] },
          "og.Sprite": { width: 0.86, height: 0.14, color: [0.90, 1.0, 0.94], layer: 4 },
        },
      },
    ],
  },
});
