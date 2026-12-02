import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    components: {
      "og.Sprite": { width: 0.75, height: 0.75, color: [0.22, 0.72, 0.9] },
      "og.Collider": { shape: "box", size: [0.7, 0.7, 1] },
      "og.Health": { value: 5, max: 5 },
      "og.Hurt": { invulnerableTicks: 30 },
      "og.HurtVolume": { shape: "box", size: [0.8, 0.8, 1], team: 1 },
      "og.Perceivable": { team: 1, eyeHeight: 0 },
      "og.Container": { slots: 4, stack: "maxStack" },
      "og.Collector": {},
    },
  },
});
