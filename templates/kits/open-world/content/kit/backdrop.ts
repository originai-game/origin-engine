import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    model: ref("base/kit/world-model"),
    children: [
      {
        name: "ground-col",
        components: {
          "og.Transform": { position: [0, -0.15, 0] },
          "og.Collider": { shape: "box", size: [32, 0.3, 28] },
        },
      },
      {
        name: "wall-north",
        components: {
          "og.Transform": { position: [0, 1.2, -13.6] },
          "og.Collider": { shape: "box", size: [32, 2.4, 0.8] },
        },
      },
      {
        name: "wall-south",
        components: {
          "og.Transform": { position: [0, 1.2, 13.6] },
          "og.Collider": { shape: "box", size: [32, 2.4, 0.8] },
        },
      },
      {
        name: "wall-west",
        components: {
          "og.Transform": { position: [-15.6, 1.2, 0] },
          "og.Collider": { shape: "box", size: [0.8, 2.4, 28] },
        },
      },
      {
        name: "wall-east",
        components: {
          "og.Transform": { position: [15.6, 1.2, 0] },
          "og.Collider": { shape: "box", size: [0.8, 2.4, 28] },
        },
      },
      // Flanking ruins columns & watchtower keep colliders (clear of the main trail centerlines).
      {
        name: "ruins-col-sw",
        components: {
          "og.Transform": { position: [-3.4, 1.8, -4.6] },
          "og.Collider": { shape: "box", size: [0.9, 3.6, 0.9] },
        },
      },
      {
        name: "ruins-col-se",
        components: {
          "og.Transform": { position: [3.4, 1.8, -4.6] },
          "og.Collider": { shape: "box", size: [0.9, 3.6, 0.9] },
        },
      },
      {
        name: "ruins-col-nw",
        components: {
          "og.Transform": { position: [-3.4, 1.8, -9.2] },
          "og.Collider": { shape: "box", size: [0.9, 3.6, 0.9] },
        },
      },
      {
        name: "ruins-col-ne",
        components: {
          "og.Transform": { position: [3.4, 1.8, -9.2] },
          "og.Collider": { shape: "box", size: [0.9, 3.6, 0.9] },
        },
      },
      {
        name: "watchtower-col",
        components: {
          "og.Transform": { position: [11.2, 2.6, 0.6] },
          "og.Collider": { shape: "box", size: [3.1, 5.2, 2.6] },
        },
      },
    ],
  },
});
