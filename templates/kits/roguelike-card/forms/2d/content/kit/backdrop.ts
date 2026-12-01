import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0.85, -3] },
      "og.Sprite": { width: 13.4, height: 6.8, color: [0.22, 0.14, 0.1], layer: -12 },
    },
    children: [
      {
        name: "felt",
        components: {
          "og.Transform": { position: [0, 0, 0.1] },
          "og.Sprite": { width: 12.2, height: 5.8, color: [0.13, 0.17, 0.23], layer: -11 },
        },
      },
      {
        name: "plinth",
        components: {
          "og.Transform": { position: [0, 0, 0.2] },
          "og.Sprite": { width: 9.4, height: 4.1, color: [0.21, 0.24, 0.31], layer: -10 },
        },
      },
      {
        name: "divider",
        components: {
          "og.Transform": { position: [0, 0, 0.3] },
          "og.Sprite": { width: 0.12, height: 3.7, color: [0.85, 0.68, 0.28], layer: -9 },
        },
      },
      {
        name: "hero-pad",
        components: {
          "og.Transform": { position: [-2.6, 0, 0.3] },
          "og.Sprite": { width: 2.3, height: 2.3, color: [0.14, 0.38, 0.64], layer: -9 },
        },
      },
      {
        name: "enemy-pad",
        components: {
          "og.Transform": { position: [2.6, 0, 0.3] },
          "og.Sprite": { width: 2.4, height: 2.4, color: [0.64, 0.18, 0.22], layer: -9 },
        },
      },
      {
        name: "brazier-tl",
        components: {
          "og.Transform": { position: [-5.3, 2.2, 0.4] },
          "og.Sprite": { width: 0.48, height: 0.48, color: [1.0, 0.62, 0.18], layer: -8 },
        },
      },
      {
        name: "brazier-tr",
        components: {
          "og.Transform": { position: [5.3, 2.2, 0.4] },
          "og.Sprite": { width: 0.48, height: 0.48, color: [1.0, 0.62, 0.18], layer: -8 },
        },
      },
      {
        name: "brazier-bl",
        components: {
          "og.Transform": { position: [-5.3, -2.2, 0.4] },
          "og.Sprite": { width: 0.48, height: 0.48, color: [1.0, 0.62, 0.18], layer: -8 },
        },
      },
      {
        name: "brazier-br",
        components: {
          "og.Transform": { position: [5.3, -2.2, 0.4] },
          "og.Sprite": { width: 0.48, height: 0.48, color: [1.0, 0.62, 0.18], layer: -8 },
        },
      },
    ],
  },
});
