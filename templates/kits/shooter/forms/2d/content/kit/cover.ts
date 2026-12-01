import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "cover",
    components: {
      "og.Sprite": { width: 2.6, height: 0.8, color: [0.58, 0.62, 0.68] },
      "og.Collider": { shape: "box", size: [2.6, 0.8, 1], layers: 1 },
    },
  },
});
