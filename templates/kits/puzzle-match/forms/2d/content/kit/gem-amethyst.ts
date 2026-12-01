import { file } from "@origingame/engine/author";

// 2D Amethyst Cylinder: wide violet cabochon drum silhouette with bright lilac band.
export default file.prefab({
  entity: {
    name: "gem-amethyst",
    children: [
      {
        name: "outline-w",
        components: {
          "og.Sprite": { width: 0.86, height: 0.48, color: [0.30, 0.08, 0.46], layer: 5 },
        },
      },
      {
        name: "outline-m",
        components: {
          "og.Sprite": { width: 0.62, height: 0.68, color: [0.30, 0.08, 0.46], layer: 5 },
        },
      },
      {
        name: "body-w",
        components: {
          "og.Sprite": { width: 0.76, height: 0.38, color: [0.68, 0.24, 0.94], layer: 6 },
        },
      },
      {
        name: "body-m",
        components: {
          "og.Sprite": { width: 0.52, height: 0.58, color: [0.68, 0.24, 0.94], layer: 6 },
        },
      },
      {
        name: "band",
        components: {
          "og.Transform": { position: [0, 0.08, 0] },
          "og.Sprite": { width: 0.60, height: 0.14, color: [0.90, 0.66, 1.0], layer: 7 },
        },
      },
    ],
  },
});
