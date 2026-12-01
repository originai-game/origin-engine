import { file } from "@origingame/engine/author";

// Crisp 2D radiant white-gold glow band indicating a Match-4+ Line-Clear special gem.
export default file.prefab({
  entity: {
    name: "special-halo",
    children: [
      {
        name: "back-glow",
        components: {
          "og.Sprite": { width: 1.02, height: 1.02, color: [1.0, 0.92, 0.45], opacity: 0.38, layer: 3 },
        },
      },
      {
        name: "stripe",
        components: {
          "og.Sprite": { width: 0.96, height: 0.14, color: [1.0, 0.98, 0.85], layer: 9 },
        },
      },
    ],
  },
});
