import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "note-accent",
    components: {
      "og.Sprite": { width: 1.48, height: 0.56, color: [0.85, 0.62, 0.10], layer: 4 },
    },
    children: [
      {
        name: "halo",
        components: {
          "og.Transform": { position: [0, 0, 0.04] },
          "og.Sprite": { width: 1.32, height: 0.42, color: [1.0, 0.92, 0.42], layer: 5 },
        },
      },
      {
        name: "star",
        components: {
          "og.Transform": { position: [0, 0, 0.08] },
          "og.Sprite": { width: 0.96, height: 0.18, color: [1.0, 1.0, 1.0], layer: 6 },
        },
      },
    ],
  },
});
