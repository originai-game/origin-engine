import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "drone",
    components: {
      "og.Sprite": { width: 0.86, height: 0.58, color: [0.58, 0.3, 0.92] },
      "og.Health": { value: 2, max: 2 },
      "og.HurtVolume": { shape: "box", size: [0.95, 0.75, 1], team: 2 },
    },
  },
});
