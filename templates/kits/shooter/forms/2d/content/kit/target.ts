import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "target",
    components: {
      "og.Sprite": { width: 0.9, height: 0.9, color: [0.9, 0.24, 0.26] },
      "og.Health": { value: 2, max: 2 },
      "og.HurtVolume": { shape: "box", size: [0.95, 0.95, 1], team: 2 },
      "og.Collider": { shape: "box", size: [0.95, 0.95, 1], sensor: true, layers: 2 },
    },
  },
});
