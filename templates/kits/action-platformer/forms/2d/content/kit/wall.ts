import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "wall",
    components: {
      "og.Sprite": { width: 0.55, height: 3.6, color: [0.32, 0.44, 0.56] },
      "og.Collider": { shape: "box", size: [0.55, 3.6, 1] },
    },
  },
});
