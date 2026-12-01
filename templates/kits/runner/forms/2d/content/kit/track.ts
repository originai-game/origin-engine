import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "track",
    components: {
      "og.Sprite": { width: 12.0, height: 0.7, color: [0.46, 0.52, 0.60] },
      "og.Collider": { shape: "box", size: [12.0, 0.7, 1.0] },
    },
  },
});
