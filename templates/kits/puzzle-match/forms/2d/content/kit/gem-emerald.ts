import { file } from "@origingame/engine/author";

// 2D Emerald Diamond: crisp 45-degree rotated emerald diamond silhouette.
export default file.prefab({
  entity: {
    name: "gem-emerald",
    children: [
      {
        name: "outline",
        components: {
          "og.Transform": { quaternion: [0, 0, 0.382683, 0.92388] },
          "og.Sprite": { width: 0.66, height: 0.66, color: [0.04, 0.34, 0.14], layer: 5 },
        },
      },
      {
        name: "body",
        components: {
          "og.Transform": { quaternion: [0, 0, 0.382683, 0.92388] },
          "og.Sprite": { width: 0.56, height: 0.56, color: [0.10, 0.80, 0.38], layer: 6 },
        },
      },
      {
        name: "inner",
        components: {
          "og.Transform": { quaternion: [0, 0, 0.382683, 0.92388] },
          "og.Sprite": { width: 0.30, height: 0.30, color: [0.56, 1.0, 0.72], layer: 7 },
        },
      },
    ],
  },
});
