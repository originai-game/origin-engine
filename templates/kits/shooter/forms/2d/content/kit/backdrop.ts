import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0, -2] },
      "og.Sprite": { width: 22, height: 15, color: [0.14, 0.17, 0.22] },
    },
    children: [
      {
        name: "wall-west",
        components: {
          "og.Transform": { position: [-10.8, 0, 2] },
          "og.Collider": { shape: "box", size: [0.4, 15, 1], layers: 1 },
        },
      },
      {
        name: "wall-east",
        components: {
          "og.Transform": { position: [10.8, 0, 2] },
          "og.Collider": { shape: "box", size: [0.4, 15, 1], layers: 1 },
        },
      },
      {
        name: "wall-north",
        components: {
          "og.Transform": { position: [0, 7.3, 2] },
          "og.Collider": { shape: "box", size: [22, 0.4, 1], layers: 1 },
        },
      },
      {
        name: "wall-south",
        components: {
          "og.Transform": { position: [0, -7.3, 2] },
          "og.Collider": { shape: "box", size: [22, 0.4, 1], layers: 1 },
        },
      },
      {
        name: "breach-line",
        components: {
          "og.Transform": { position: [0, -6.3, 1.2] },
          "og.Sprite": { width: 21.2, height: 0.14, color: [0.88, 0.24, 0.22] },
        },
      },
    ],
  },
});
