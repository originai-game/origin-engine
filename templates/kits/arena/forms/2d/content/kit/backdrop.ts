import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0, -2] },
      "og.Sprite": { width: 20, height: 16, color: [0.72, 0.62, 0.46] },
    },
    children: [
      {
        name: "ring-outer",
        components: {
          "og.Transform": { position: [0, 0, 0.2] },
          "og.Sprite": { width: 6.2, height: 6.2, color: [0.58, 0.42, 0.28] },
        },
      },
      {
        name: "ring-inner",
        components: {
          "og.Transform": { position: [0, 0, 0.3] },
          "og.Sprite": { width: 5.2, height: 5.2, color: [0.72, 0.62, 0.46] },
        },
      },
      {
        name: "ring-seal",
        components: {
          "og.Transform": { position: [0, 0, 0.4] },
          "og.Sprite": { width: 1.3, height: 1.3, color: [0.76, 0.56, 0.24] },
        },
      },
      {
        name: "wall-north",
        components: {
          "og.Transform": { position: [0, 8.1, 2] },
          "og.Sprite": { width: 20.8, height: 0.65, color: [0.52, 0.48, 0.44] },
          "og.Collider": { shape: "box", size: [20.8, 0.65, 1], layers: 1 },
        },
      },
      {
        name: "wall-south",
        components: {
          "og.Transform": { position: [0, -8.1, 2] },
          "og.Sprite": { width: 20.8, height: 0.65, color: [0.52, 0.48, 0.44] },
          "og.Collider": { shape: "box", size: [20.8, 0.65, 1], layers: 1 },
        },
      },
      {
        name: "wall-west",
        components: {
          "og.Transform": { position: [-10.1, 0, 2] },
          "og.Sprite": { width: 0.65, height: 16.8, color: [0.52, 0.48, 0.44] },
          "og.Collider": { shape: "box", size: [0.65, 16.8, 1], layers: 1 },
        },
      },
      {
        name: "wall-east",
        components: {
          "og.Transform": { position: [10.1, 0, 2] },
          "og.Sprite": { width: 0.65, height: 16.8, color: [0.52, 0.48, 0.44] },
          "og.Collider": { shape: "box", size: [0.65, 16.8, 1], layers: 1 },
        },
      },
    ],
  },
});
