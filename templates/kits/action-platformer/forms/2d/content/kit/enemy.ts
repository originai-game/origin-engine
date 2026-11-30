import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "enemy",
    components: {
      "og.Sprite": { width: 0.8, height: 0.85, color: [0.9, 0.25, 0.3] },
      "og.Health": { value: 2, max: 2 },
      "og.HurtVolume": { shape: "box", size: [0.9, 0.9, 1], team: 2 },
    },
  },
});
