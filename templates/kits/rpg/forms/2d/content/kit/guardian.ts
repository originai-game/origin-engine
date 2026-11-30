import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "guardian",
    components: {
      "og.Sprite": { width: 1.0, height: 1.0, color: [0.85, 0.25, 0.28] },
      "og.Health": { value: 4, max: 4 },
      "og.HurtVolume": { shape: "box", size: [1.05, 1.05, 1], team: 2 },
    },
  },
});
