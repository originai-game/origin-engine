import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "note-1",
    components: {
      "og.Sprite": { width: 1.36, height: 0.46, color: [0.10, 0.34, 0.24], layer: 4 },
    },
    children: [
      {
        name: "gem",
        components: {
          "og.Transform": { position: [0, 0, 0.04] },
          "og.Sprite": { width: 1.20, height: 0.34, color: [0.22, 0.94, 0.62], layer: 5 },
        },
      },
      {
        name: "core",
        components: {
          "og.Transform": { position: [0, 0, 0.08] },
          "og.Sprite": { width: 0.84, height: 0.12, color: [0.94, 1.0, 0.96], layer: 6 },
        },
      },
    ],
  },
});
