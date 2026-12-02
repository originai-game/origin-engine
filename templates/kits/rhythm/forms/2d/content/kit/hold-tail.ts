import { file } from "@origingame/engine/author";

// Unit-height (height = 1) glowing sustain ribbon stretched along Y by Transform.scale.y.
export default file.prefab({
  entity: {
    name: "hold-tail",
    components: {
      "og.Sprite": { width: 0.58, height: 1.0, color: [0.16, 0.86, 0.94], layer: 3 },
    },
    children: [
      {
        name: "core",
        components: {
          "og.Transform": { position: [0, 0, 0.04] },
          "og.Sprite": { width: 0.22, height: 1.0, color: [0.94, 0.99, 1.0], layer: 4 },
        },
      },
    ],
  },
});
