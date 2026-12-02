import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0, -2] },
      "og.Sprite": { width: 22, height: 16, color: [0.16, 0.28, 0.2] },
    },
    children: [
      {
        name: "plaza",
        components: {
          "og.Transform": { position: [0, -2.2, 0.2] },
          "og.Sprite": { width: 7, height: 6, color: [0.42, 0.4, 0.36] },
        },
      },
      {
        name: "wall-north",
        components: {
          "og.Transform": { position: [0, 7.8, 0.5] },
          "og.Sprite": { width: 22, height: 0.6, color: [0.36, 0.35, 0.32] },
          "og.Collider": { shape: "box", size: [22, 0.6, 1], layers: 1 },
        },
      },
      {
        name: "wall-south",
        components: {
          "og.Transform": { position: [0, -7.8, 0.5] },
          "og.Sprite": { width: 22, height: 0.6, color: [0.36, 0.35, 0.32] },
          "og.Collider": { shape: "box", size: [22, 0.6, 1], layers: 1 },
        },
      },
      {
        name: "wall-west",
        components: {
          "og.Transform": { position: [-10.8, 0, 0.5] },
          "og.Sprite": { width: 0.6, height: 16, color: [0.36, 0.35, 0.32] },
          "og.Collider": { shape: "box", size: [0.6, 16, 1], layers: 1 },
        },
      },
      {
        name: "wall-east",
        components: {
          "og.Transform": { position: [10.8, 0, 0.5] },
          "og.Sprite": { width: 0.6, height: 16, color: [0.36, 0.35, 0.32] },
          "og.Collider": { shape: "box", size: [0.6, 16, 1], layers: 1 },
        },
      },
    ],
  },
});
