import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    model: ref("base/kit/hero-model"),
    components: {
      "og.Collider": { shape: "capsule", radius: 0.3, height: 0.65 },
      "og.CharacterController": {
        jumpSpeed: 13.0,
        gravityScale: 3.1,
        coyoteTime: 0.15,
        jumpBuffer: 0.15,
        stepHeight: 0.25,
        snapDistance: 0.1,
        pushBodies: false,
      },
      "og.Health": { value: 5, max: 5 },
      "og.Hurt": { invulnerableTicks: 40 },
      "og.HurtVolume": { shape: "box", size: [0.65, 1.25, 0.65], team: 1 },
      "og.Perceivable": { team: 1, eyeHeight: 0.3 },
      "og.Container": { slots: 4, stack: "maxStack" },
      "og.Collector": {},
      "og.Attack": {
        starters: [{ entity: "to-slash-1" }],
        volumes: [{ entity: "blade" }],
      },
    },
    children: [
      {
        name: "blade",
        components: {
          // Local +Z is the hero's facing direction; rotating kit-player rotates the hitbox with it.
          "og.Transform": { position: [0, 0.05, 0.85] },
          "og.HitVolume": { shape: "box", size: [1.3, 1.0, 1.4], team: 1 },
        },
      },
      {
        name: "ability-dash",
        components: {
          "og.Ability": {
            action: "kit.dash",
            maxCharges: 1,
            charges: 1,
            rechargeTicks: 54,
            lockTicks: 14,
          },
        },
      },
      {
        name: "slash-1",
        components: {
          "og.AttackMove": {
            startup: 3,
            active: 6,
            recovery: 9,
            damage: 1,
            volumes: 1,
            cancelOpen: 10,
            cancelClose: 18,
            links: [{ entity: "../to-slash-2" }],
          },
        },
      },
      {
        name: "slash-2",
        components: {
          "og.AttackMove": {
            startup: 4,
            active: 7,
            recovery: 11,
            damage: 2,
            volumes: 1,
            cancelOpen: 12,
            cancelClose: 22,
          },
        },
      },
      {
        name: "to-slash-1",
        components: {
          "og.AttackLink": { action: "kit.attack", to: { entity: "../slash-1" } },
        },
      },
      {
        name: "to-slash-2",
        components: {
          "og.AttackLink": { action: "kit.attack", to: { entity: "../slash-2" }, open: 5, close: 17 },
        },
      },
    ],
  },
});
