import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-cursor",
    children: [
      {
        name: "bar-n",
        components: {
          "og.Transform": { position: [0, 0.96, 0.04] },
          "og.Sprite": { width: 2.08, height: 0.16, color: [1.0, 0.84, 0.22], layer: 6 },
        },
      },
      {
        name: "bar-s",
        components: {
          "og.Transform": { position: [0, -0.96, 0.04] },
          "og.Sprite": { width: 2.08, height: 0.16, color: [1.0, 0.84, 0.22], layer: 6 },
        },
      },
      {
        name: "bar-w",
        components: {
          "og.Transform": { position: [-0.96, 0, 0.04] },
          "og.Sprite": { width: 0.16, height: 2.08, color: [1.0, 0.84, 0.22], layer: 6 },
        },
      },
      {
        name: "bar-e",
        components: {
          "og.Transform": { position: [0.96, 0, 0.04] },
          "og.Sprite": { width: 0.16, height: 2.08, color: [1.0, 0.84, 0.22], layer: 6 },
        },
      },
    ],
  },
});
