import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "pad",
    children: [
      {
        name: "pad-rim",
        components: {
          "og.Transform": { position: [0, 0, -0.04] },
          "og.Sprite": { width: 1.72, height: 1.72, color: [0.60, 0.64, 0.70], layer: -6 },
        },
      },
      {
        name: "pad-slab",
        components: {
          "og.Transform": { position: [0, 0, -0.02] },
          "og.Sprite": { width: 1.42, height: 1.42, color: [0.87, 0.89, 0.92], layer: -5 },
        },
      },
      {
        name: "pad-center",
        components: {
          "og.Transform": { position: [0, 0, 0] },
          "og.Sprite": { width: 0.36, height: 0.36, color: [0.84, 0.70, 0.28], layer: -4 },
        },
      },
    ],
  },
});
