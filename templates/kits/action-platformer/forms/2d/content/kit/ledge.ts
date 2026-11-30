import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "ledge",
    components: {
      "og.Sprite": { width: 4.2, height: 0.8, color: [0.36, 0.56, 0.5] },
      "og.Collider": { shape: "box", size: [4.2, 0.8, 1] },
    },
  },
});
