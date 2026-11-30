import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "plate",
    components: {
      "og.Sprite": { width: 1.2, height: 0.2, color: [0.95, 0.74, 0.18] },
      "og.Toggle": { plate: true },
      "og.Collider": { shape: "box", size: [1.3, 0.4, 1], sensor: true },
    },
  },
});
