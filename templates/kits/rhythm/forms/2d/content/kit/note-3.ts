import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "note-3",
    components: {
      "og.Sprite": { width: 1.36, height: 0.46, color: [0.38, 0.12, 0.26], layer: 4 },
    },
    children: [
      {
        name: "gem",
        components: {
          "og.Transform": { position: [0, 0, 0.04] },
          "og.Sprite": { width: 1.20, height: 0.34, color: [1.0, 0.30, 0.68], layer: 5 },
        },
      },
      {
        name: "core",
        components: {
          "og.Transform": { position: [0, 0, 0.08] },
          "og.Sprite": { width: 0.84, height: 0.12, color: [1.0, 0.92, 0.97], layer: 6 },
        },
      },
    ],
  },
});
