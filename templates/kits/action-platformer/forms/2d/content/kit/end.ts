import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "exit",
    components: {
      "og.Sprite": { width: 0.9, height: 1.9, color: [0.22, 0.88, 0.56] },
    },
  },
});
