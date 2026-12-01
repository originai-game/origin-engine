import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "note-0",
    components: {
      "og.Sprite": { width: 1.36, height: 0.46, color: [0.10, 0.28, 0.38], layer: 4 },
    },
    children: [
      {
        name: "gem",
        components: {
          "og.Transform": { position: [0, 0, 0.04] },
          "og.Sprite": { width: 1.20, height: 0.34, color: [0.16, 0.88, 1.0], layer: 5 },
        },
      },
      {
        name: "core",
        components: {
          "og.Transform": { position: [0, 0, 0.08] },
          "og.Sprite": { width: 0.84, height: 0.12, color: [0.95, 0.99, 1.0], layer: 6 },
        },
      },
    ],
  },
});
