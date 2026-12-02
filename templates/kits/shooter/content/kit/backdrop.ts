import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    model: ref("base/kit/arena-model"),
    children: [
      {
        name: "deck-col",
        components: {
          "og.Transform": { position: [0, -0.15, 0] },
          "og.Collider": { shape: "box", size: [22, 0.3, 18], layers: 1 },
        },
      },
      {
        name: "wall-west",
        components: {
          "og.Transform": { position: [-10.8, 0.7, 0] },
          "og.Collider": { shape: "box", size: [0.4, 1.4, 18], layers: 1 },
        },
      },
      {
        name: "wall-east",
        components: {
          "og.Transform": { position: [10.8, 0.7, 0] },
          "og.Collider": { shape: "box", size: [0.4, 1.4, 18], layers: 1 },
        },
      },
      {
        name: "wall-north",
        components: {
          "og.Transform": { position: [0, 0.7, -8.8] },
          "og.Collider": { shape: "box", size: [21.2, 1.4, 0.4], layers: 1 },
        },
      },
      {
        name: "wall-south",
        components: {
          "og.Transform": { position: [0, 0.7, 8.8] },
          "og.Collider": { shape: "box", size: [21.2, 1.4, 0.4], layers: 1 },
        },
      },
    ],
  },
});
