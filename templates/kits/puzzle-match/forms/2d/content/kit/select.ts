import { file } from "@origingame/engine/author";

// Crisp 2D cyan-white selection lock indicator inside the selected cell.
export default file.prefab({
  entity: {
    name: "kit-select",
    children: [
      {
        name: "top",
        components: {
          "og.Transform": { position: [0, 0.44, 0] },
          "og.Sprite": { width: 0.96, height: 0.08, color: [0.46, 0.96, 1.0], layer: 13 },
        },
      },
      {
        name: "bottom",
        components: {
          "og.Transform": { position: [0, -0.44, 0] },
          "og.Sprite": { width: 0.96, height: 0.08, color: [0.46, 0.96, 1.0], layer: 13 },
        },
      },
      {
        name: "left",
        components: {
          "og.Transform": { position: [-0.44, 0, 0] },
          "og.Sprite": { width: 0.08, height: 0.96, color: [0.46, 0.96, 1.0], layer: 13 },
        },
      },
      {
        name: "right",
        components: {
          "og.Transform": { position: [0.44, 0, 0] },
          "og.Sprite": { width: 0.08, height: 0.96, color: [0.46, 0.96, 1.0], layer: 13 },
        },
      },
    ],
  },
});
