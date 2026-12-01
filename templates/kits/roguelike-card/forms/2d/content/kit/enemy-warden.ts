import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "enemy-2",
    components: {
      "og.Sprite": { width: 1.38, height: 1.68, color: [0.24, 0.18, 0.32], layer: 2 },
      "og.Health": { value: 40, max: 40 },
      "og.Hurt": { invulnerableTicks: 0, staggerTicks: 0 },
    },
    children: [
      {
        name: "core",
        components: {
          "og.Transform": { position: [-0.25, 0.15, 0.1] },
          "og.Sprite": { width: 0.42, height: 0.54, color: [0.95, 0.24, 0.24], layer: 3 },
        },
      },
      {
        name: "crown",
        components: {
          "og.Transform": { position: [0, 0.95, 0.1] },
          "og.Sprite": { width: 0.82, height: 0.38, color: [0.96, 0.76, 0.24], layer: 3 },
        },
      },
      {
        name: "greatsword",
        components: {
          "og.Transform": { position: [-0.88, 0.18, 0.2] },
          "og.Sprite": { width: 0.96, height: 0.24, color: [0.95, 0.26, 0.26], layer: 4 },
        },
      },
    ],
  },
});
