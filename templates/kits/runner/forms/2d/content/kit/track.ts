import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "track",
    components: {
      "og.Sprite": { width: 12.0, height: 0.7, color: [0.34, 0.40, 0.50] },
      "og.Collider": { shape: "box", size: [12.0, 0.7, 1.0] },
    },
    children: [
      {
        name: "track-top",
        components: {
          "og.Transform": { position: [0, 0.28, 0.02] },
          "og.Sprite": { width: 12.0, height: 0.14, color: [0.76, 0.84, 0.92] },
        },
      },
      {
        name: "track-stripe",
        components: {
          "og.Transform": { position: [0, 0.14, 0.02] },
          "og.Sprite": { width: 12.0, height: 0.06, color: [0.20, 0.76, 0.94] },
        },
      },
      {
        name: "track-underside",
        components: {
          "og.Transform": { position: [0, -0.26, 0.01] },
          "og.Sprite": { width: 12.0, height: 0.18, color: [0.22, 0.27, 0.36] },
        },
      },
      {
        name: "track-strut-l",
        components: {
          "og.Transform": { position: [-4.2, -1.6, -0.15] },
          "og.Sprite": { width: 0.48, height: 2.8, color: [0.24, 0.30, 0.40] },
        },
      },
      {
        name: "track-strut-r",
        components: {
          "og.Transform": { position: [4.2, -1.6, -0.15] },
          "og.Sprite": { width: 0.48, height: 2.8, color: [0.24, 0.30, 0.40] },
        },
      },
    ],
  },
});
