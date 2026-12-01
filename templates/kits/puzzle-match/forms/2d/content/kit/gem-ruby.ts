import { file } from "@origingame/engine/author";

// 2D Ruby Prism: tall pointed vertical crimson crystal silhouette.
export default file.prefab({
  entity: {
    name: "gem-ruby",
    children: [
      {
        name: "outline-v",
        components: {
          "og.Sprite": { width: 0.54, height: 0.90, color: [0.42, 0.04, 0.09], layer: 5 },
        },
      },
      {
        name: "outline-h",
        components: {
          "og.Sprite": { width: 0.74, height: 0.54, color: [0.42, 0.04, 0.09], layer: 5 },
        },
      },
      {
        name: "body-v",
        components: {
          "og.Sprite": { width: 0.44, height: 0.80, color: [0.92, 0.14, 0.24], layer: 6 },
        },
      },
      {
        name: "body-h",
        components: {
          "og.Sprite": { width: 0.64, height: 0.44, color: [0.92, 0.14, 0.24], layer: 6 },
        },
      },
      {
        name: "facet",
        components: {
          "og.Transform": { position: [-0.06, 0.12, 0] },
          "og.Sprite": { width: 0.24, height: 0.42, color: [1.0, 0.54, 0.60], layer: 7 },
        },
      },
    ],
  },
});
