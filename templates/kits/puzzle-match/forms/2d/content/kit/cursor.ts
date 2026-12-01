import { file } from "@origingame/engine/author";

// Crisp 2D hollow golden cursor frame around the active cell.
export default file.prefab({
  entity: {
    name: "kit-cursor",
    children: [
      {
        name: "top",
        components: {
          "og.Transform": { position: [0, 0.52, 0] },
          "og.Sprite": { width: 1.12, height: 0.09, color: [1.0, 0.86, 0.24], layer: 12 },
        },
      },
      {
        name: "bottom",
        components: {
          "og.Transform": { position: [0, -0.52, 0] },
          "og.Sprite": { width: 1.12, height: 0.09, color: [1.0, 0.86, 0.24], layer: 12 },
        },
      },
      {
        name: "left",
        components: {
          "og.Transform": { position: [-0.52, 0, 0] },
          "og.Sprite": { width: 0.09, height: 1.12, color: [1.0, 0.86, 0.24], layer: 12 },
        },
      },
      {
        name: "right",
        components: {
          "og.Transform": { position: [0.52, 0, 0] },
          "og.Sprite": { width: 0.09, height: 1.12, color: [1.0, 0.86, 0.24], layer: 12 },
        },
      },
    ],
  },
});
