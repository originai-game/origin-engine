import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "hurdle",
    components: {
      "og.Sprite": { width: 0.65, height: 0.68, color: [0.94, 0.34, 0.22] },
      "og.Collider": { shape: "box", size: [0.65, 0.68, 0.8], sensor: true },
    },
  },
});
