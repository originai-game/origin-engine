import { file } from "@origingame/engine/author";

// Crisp 2D frosted ice tile plate underneath gems until cracked by a match.
export default file.prefab({
  entity: {
    name: "ice-tile",
    children: [
      {
        name: "frost-fill",
        components: {
          "og.Sprite": { width: 1.04, height: 1.04, color: [0.58, 0.88, 1.0], opacity: 0.72, layer: 1 },
        },
      },
      {
        name: "frost-top",
        components: {
          "og.Transform": { position: [0, 0.48, 0] },
          "og.Sprite": { width: 1.06, height: 0.08, color: [0.88, 0.98, 1.0], layer: 2 },
        },
      },
      {
        name: "frost-bottom",
        components: {
          "og.Transform": { position: [0, -0.48, 0] },
          "og.Sprite": { width: 1.06, height: 0.08, color: [0.88, 0.98, 1.0], layer: 2 },
        },
      },
      {
        name: "frost-left",
        components: {
          "og.Transform": { position: [-0.48, 0, 0] },
          "og.Sprite": { width: 0.08, height: 1.06, color: [0.88, 0.98, 1.0], layer: 2 },
        },
      },
      {
        name: "frost-right",
        components: {
          "og.Transform": { position: [0.48, 0, 0] },
          "og.Sprite": { width: 0.08, height: 1.06, color: [0.88, 0.98, 1.0], layer: 2 },
        },
      },
    ],
  },
});
