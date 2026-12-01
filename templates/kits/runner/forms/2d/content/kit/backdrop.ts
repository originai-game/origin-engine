import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [34, 1.8, -3] },
      "og.Sprite": { width: 120, height: 28, color: [0.86, 0.90, 0.95] },
    },
  },
});
