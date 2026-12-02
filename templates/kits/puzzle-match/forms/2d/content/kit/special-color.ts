import { file } from "@origingame/engine/author";

// Radiant 2D prismatic halo marking a Match-5 Color-Bomb gem.
export default file.prefab({
  entity: {
    name: "special-color",
    children: [
      {
        name: "prism-glow-outer",
        components: {
          "og.Sprite": { width: 1.06, height: 1.06, color: [0.96, 0.34, 0.92], opacity: 0.42, layer: 3 },
        },
      },
      {
        name: "prism-glow-inner",
        components: {
          "og.Sprite": { width: 0.86, height: 0.86, color: [0.30, 0.94, 1.0], opacity: 0.46, layer: 4 },
        },
      },
      {
        name: "star-h",
        components: {
          "og.Sprite": { width: 0.94, height: 0.14, color: [1.0, 0.98, 0.92], layer: 10 },
        },
      },
      {
        name: "star-v",
        components: {
          "og.Sprite": { width: 0.14, height: 0.94, color: [1.0, 0.98, 0.92], layer: 10 },
        },
      },
    ],
  },
});
