import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    model: ref("base/kit/player-model"),
    components: {
      "og.Collider": { shape: "capsule", radius: 0.35, height: 0.8 },
      "og.CharacterController": { jumpSpeed: 0, gravityScale: 1, stepHeight: 0.25, snapDistance: 0.1, pushBodies: false },
      "og.Health": { value: 5, max: 5 },
      "og.Hurt": { invulnerableTicks: 30 },
      "og.HurtVolume": { shape: "box", size: [0.8, 1.5, 0.8], team: 1 },
      "og.Perceivable": { team: 1, eyeHeight: 0.25 },
      "og.Container": { slots: 4, stack: "maxStack" },
      "og.Collector": {},
    },
  },
});
