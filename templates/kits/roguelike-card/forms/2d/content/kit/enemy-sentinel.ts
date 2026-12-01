import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "enemy-0",
    components: {
      "og.Sprite": { width: 1.15, height: 1.35, color: [0.78, 0.32, 0.24], layer: 2 },
      "og.Health": { value: 24, max: 24 },
      "og.Hurt": { invulnerableTicks: 0, staggerTicks: 0 },
    },
    children: [
      {
        name: "eye",
        components: {
          "og.Transform": { position: [-0.28, 0.26, 0.1] },
          "og.Sprite": { width: 0.42, height: 0.2, color: [1.0, 0.76, 0.22], layer: 3 },
        },
      },
      {
        name: "hammer",
        components: {
          "og.Transform": { position: [-0.72, 0.08, 0.2] },
          "og.Sprite": { width: 0.44, height: 0.78, color: [0.42, 0.45, 0.52], layer: 4 },
        },
      },
    ],
  },
});
