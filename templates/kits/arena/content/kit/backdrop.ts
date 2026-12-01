import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    model: ref("base/kit/colosseum-model"),
    children: [
      {
        name: "floor-col",
        components: {
          "og.Transform": { position: [0, -0.15, 0] },
          "og.Collider": { shape: "box", size: [20, 0.3, 16], layers: 1 },
        },
      },
      {
        name: "wall-north",
        components: {
          "og.Transform": { position: [0, 0.85, -8.1] },
          "og.Collider": { shape: "box", size: [20.6, 1.7, 0.6], layers: 1 },
        },
      },
      {
        name: "wall-south",
        components: {
          "og.Transform": { position: [0, 0.85, 8.1] },
          "og.Collider": { shape: "box", size: [20.6, 1.7, 0.6], layers: 1 },
        },
      },
      {
        name: "wall-west",
        components: {
          "og.Transform": { position: [-10.1, 0.85, 0] },
          "og.Collider": { shape: "box", size: [0.6, 1.7, 16.6], layers: 1 },
        },
      },
      {
        name: "wall-east",
        components: {
          "og.Transform": { position: [10.1, 0.85, 0] },
          "og.Collider": { shape: "box", size: [0.6, 1.7, 16.6], layers: 1 },
        },
      },
    ],
  },
});
