import { file } from "@origingame/engine/author";

// Crisp 2D fiery ember blast frame indicating an L/T-match 3x3 Bomb gem.
export default file.prefab({
  entity: {
    name: "special-bomb",
    children: [
      {
        name: "blast-glow",
        components: {
          "og.Sprite": { width: 1.04, height: 1.04, color: [1.0, 0.38, 0.10], opacity: 0.42, layer: 3 },
        },
      },
      {
        name: "bar-top",
        components: {
          "og.Transform": { position: [0, 0.40, 0] },
          "og.Sprite": { width: 0.84, height: 0.10, color: [1.0, 0.68, 0.22], layer: 9 },
        },
      },
      {
        name: "bar-bottom",
        components: {
          "og.Transform": { position: [0, -0.40, 0] },
          "og.Sprite": { width: 0.84, height: 0.10, color: [1.0, 0.68, 0.22], layer: 9 },
        },
      },
      {
        name: "bar-left",
        components: {
          "og.Transform": { position: [-0.40, 0, 0] },
          "og.Sprite": { width: 0.10, height: 0.84, color: [1.0, 0.68, 0.22], layer: 9 },
        },
      },
      {
        name: "bar-right",
        components: {
          "og.Transform": { position: [0.40, 0, 0] },
          "og.Sprite": { width: 0.10, height: 0.84, color: [1.0, 0.68, 0.22], layer: 9 },
        },
      },
      {
        name: "core",
        components: {
          "og.Sprite": { width: 0.22, height: 0.22, color: [1.0, 0.94, 0.65], layer: 10 },
        },
      },
    ],
  },
});
