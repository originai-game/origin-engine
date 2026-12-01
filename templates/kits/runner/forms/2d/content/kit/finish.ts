import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "finish",
    components: {
      "og.Sprite": { width: 0.85, height: 3.4, color: [0.16, 0.80, 0.48] },
    },
  },
});
