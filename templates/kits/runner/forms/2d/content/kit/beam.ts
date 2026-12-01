import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "beam",
    components: {
      "og.Sprite": { width: 2.0, height: 0.76, color: [0.96, 0.52, 0.14] },
      "og.Collider": { shape: "box", size: [2.0, 0.76, 0.8], sensor: true },
    },
  },
});
