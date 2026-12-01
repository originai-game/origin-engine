import { file } from "@origingame/engine/author";

// 2D Amber Octahedron: crisp 8-point golden star silhouette.
export default file.prefab({
  entity: {
    name: "gem-amber",
    children: [
      {
        name: "outline-sq",
        components: {
          "og.Sprite": { width: 0.64, height: 0.64, color: [0.52, 0.28, 0.02], layer: 5 },
        },
      },
      {
        name: "outline-dia",
        components: {
          "og.Transform": { quaternion: [0, 0, 0.382683, 0.92388] },
          "og.Sprite": { width: 0.64, height: 0.64, color: [0.52, 0.28, 0.02], layer: 5 },
        },
      },
      {
        name: "body-sq",
        components: {
          "og.Sprite": { width: 0.54, height: 0.54, color: [0.98, 0.68, 0.10], layer: 6 },
        },
      },
      {
        name: "body-dia",
        components: {
          "og.Transform": { quaternion: [0, 0, 0.382683, 0.92388] },
          "og.Sprite": { width: 0.54, height: 0.54, color: [0.98, 0.68, 0.10], layer: 6 },
        },
      },
      {
        name: "core",
        components: {
          "og.Transform": { quaternion: [0, 0, 0.382683, 0.92388] },
          "og.Sprite": { width: 0.24, height: 0.24, color: [1.0, 0.94, 0.64], layer: 7 },
        },
      },
    ],
  },
});
