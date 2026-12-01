import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "enemy-1",
    components: {
      "og.Sprite": { width: 1.05, height: 1.4, color: [0.48, 0.22, 0.62], layer: 2 },
      "og.Health": { value: 30, max: 30 },
      "og.Hurt": { invulnerableTicks: 0, staggerTicks: 0 },
    },
    children: [
      {
        name: "hood",
        components: {
          "og.Transform": { position: [0, 0.68, 0.1] },
          "og.Sprite": { width: 0.58, height: 0.48, color: [0.22, 0.78, 0.42], layer: 3 },
        },
      },
      {
        name: "staff",
        components: {
          "og.Transform": { position: [-0.66, 0.1, 0.2] },
          "og.Sprite": { width: 0.26, height: 1.45, color: [0.42, 0.96, 0.36], layer: 4 },
        },
      },
    ],
  },
});
