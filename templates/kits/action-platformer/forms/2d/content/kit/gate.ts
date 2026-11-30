import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "gate",
    components: {
      "og.Sprite": { width: 0.45, height: 2.2, color: [0.8, 0.38, 0.24] },
      "og.Collider": { shape: "box", size: [0.45, 2.2, 1] },
    },
  },
});
