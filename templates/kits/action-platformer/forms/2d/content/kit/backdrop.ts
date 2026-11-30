import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [3, 0, -2] },
      "og.Sprite": { width: 32, height: 18, color: [0.11, 0.15, 0.22] },
    },
  },
});
