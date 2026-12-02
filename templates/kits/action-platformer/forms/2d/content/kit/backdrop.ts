import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [8, 1.5, -2] },
      "og.Sprite": { width: 64, height: 28, color: [0.11, 0.15, 0.22] },
    },
  },
});
