import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    model: ref("base/kit/runner-model"),
    components: {
      "og.Collider": { shape: "capsule", radius: 0.3, height: 0.56 },
      "og.CharacterController": {
        jumpSpeed: 9.6,
        gravityScale: 2.35,
        coyoteTime: 0.14,
        jumpBuffer: 0.14,
        stepHeight: 0.1,
        snapDistance: 0.12,
        pushBodies: false,
      },
      "og.Health": { value: 3, max: 3 },
      "og.Hurt": { invulnerableTicks: 48 },
      "og.Container": { slots: 4, stack: "maxStack" },
      "og.Collector": {},
    },
    children: [
      {
        name: "ability-boost",
        components: {
          "og.Ability": {
            action: "kit.boost",
            maxCharges: 1,
            charges: 1,
            rechargeTicks: 180,
            lockTicks: 30,
          },
        },
      },
    ],
  },
});
