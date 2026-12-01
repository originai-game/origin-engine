import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "extractor",
    components: {
      "og.Sprite": { width: 1.02, height: 1.02, color: [0.30, 0.34, 0.42], layer: 1 },
    },
    children: [
      {
        name: "trim",
        components: {
          "og.Transform": { position: [0, 0.36, 0.01] },
          "og.Sprite": { width: 1.04, height: 0.22, color: [0.96, 0.56, 0.14], layer: 2 },
        },
      },
      {
        name: "piston",
        components: {
          "og.Transform": { position: [0, 0, 0.03] },
          "og.Sprite": { width: 0.44, height: 0.58, color: [1.0, 0.76, 0.22], layer: 3 },
        },
        children: [
          {
            name: "bit",
            components: {
              "og.Transform": { position: [0, -0.22, 0.01] },
              "og.Sprite": { width: 0.24, height: 0.24, color: [0.88, 0.92, 0.96], layer: 4 },
            },
          },
        ],
      },
    ],
  },
});
