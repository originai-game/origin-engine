import { file } from "@origingame/engine/author";

// 2D Sapphire Cube: chunky royal blue beveled square silhouette.
export default file.prefab({
  entity: {
    name: "gem-sapphire",
    children: [
      {
        name: "outline",
        components: {
          "og.Sprite": { width: 0.82, height: 0.82, color: [0.06, 0.18, 0.46], layer: 5 },
        },
      },
      {
        name: "body",
        components: {
          "og.Sprite": { width: 0.72, height: 0.72, color: [0.14, 0.44, 0.96], layer: 6 },
        },
      },
      {
        name: "table",
        components: {
          "og.Sprite": { width: 0.44, height: 0.44, color: [0.42, 0.74, 1.0], layer: 7 },
        },
      },
      {
        name: "glint",
        components: {
          "og.Transform": { position: [-0.12, 0.12, 0] },
          "og.Sprite": { width: 0.16, height: 0.16, color: [0.85, 0.96, 1.0], layer: 8 },
        },
      },
    ],
  },
});
