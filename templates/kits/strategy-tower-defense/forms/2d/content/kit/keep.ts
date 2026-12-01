import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-keep",
    components: {
      "og.Health": { value: 8, max: 8 },
    },
    children: [
      {
        name: "keep-plinth",
        components: {
          "og.Transform": { position: [0, 0, -0.05] },
          "og.Sprite": { width: 2.55, height: 3.05, color: [0.56, 0.60, 0.68], layer: -4 },
        },
      },
      {
        name: "keep-body",
        components: {
          "og.Transform": { position: [0.08, 0, 0] },
          "og.Sprite": { width: 2.05, height: 2.45, color: [0.86, 0.88, 0.91], layer: -3 },
        },
      },
      {
        name: "keep-roof",
        components: {
          "og.Transform": { position: [0.08, 0, 0.04] },
          "og.Sprite": { width: 1.25, height: 1.45, color: [0.18, 0.44, 0.84], layer: -2 },
        },
      },
      {
        name: "keep-finial",
        components: {
          "og.Transform": { position: [0.08, 0, 0.08] },
          "og.Sprite": { width: 0.42, height: 0.42, color: [0.95, 0.76, 0.22], layer: -1 },
        },
      },
      {
        name: "keep-gate",
        components: {
          "og.Transform": { position: [-0.95, 0, 0.04] },
          "og.Sprite": { width: 0.34, height: 0.96, color: [0.34, 0.24, 0.16], layer: -2 },
        },
      },
    ],
  },
});
