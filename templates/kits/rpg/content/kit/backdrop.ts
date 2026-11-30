import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    model: ref("base/kit/courtyard-model"),
    children: [
      {
        name: "ground-col",
        components: {
          "og.Transform": { position: [0, -0.15, 0] },
          "og.Collider": { shape: "box", size: [22, 0.3, 18] },
        },
      },
      {
        name: "wall-north",
        components: {
          "og.Transform": { position: [0, 0.6, -8.8] },
          "og.Collider": { shape: "box", size: [22, 1.2, 0.5] },
        },
      },
      {
        name: "wall-south",
        components: {
          "og.Transform": { position: [0, 0.6, 8.8] },
          "og.Collider": { shape: "box", size: [22, 1.2, 0.5] },
        },
      },
      {
        name: "wall-west",
        components: {
          "og.Transform": { position: [-10.8, 0.6, 0] },
          "og.Collider": { shape: "box", size: [0.5, 1.2, 18] },
        },
      },
      {
        name: "wall-east",
        components: {
          "og.Transform": { position: [10.8, 0.6, 0] },
          "og.Collider": { shape: "box", size: [0.5, 1.2, 18] },
        },
      },
    ],
  },
});
