import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    model: ref("base/kit/gladiator-model"),
    components: {
      "og.Collider": { shape: "capsule", radius: 0.35, height: 0.78 },
      "og.CharacterController": {
        jumpSpeed: 0,
        gravityScale: 1,
        stepHeight: 0.25,
        snapDistance: 0.1,
        pushBodies: false,
      },
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { invulnerableTicks: 34 },
      "og.HurtVolume": { shape: "box", size: [0.8, 1.5, 0.8], team: 1 },
      "og.Perceivable": { team: 1, eyeHeight: 0.25 },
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
          "og.Transform": { position: [0, 0.1, -1.05] },
          "og.HitVolume": { shape: "box", size: [2.0, 1.35, 1.75], team: 1 },
        },
      },
      {
        name: "slash-1",
        components: {
          "og.AttackMove": {
            startup: 2,
            active: 7,
            recovery: 8,
            damage: 2,
            volumes: 1,
            cancelOpen: 8,
            cancelClose: 17,
            links: [{ entity: "../to-slash-2" }],
          },
        },
      },
      {
        name: "slash-2",
        components: {
          "og.AttackMove": {
            startup: 3,
            active: 8,
            recovery: 10,
            damage: 3,
            volumes: 1,
            cancelOpen: 10,
            cancelClose: 21,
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
          "og.AttackLink": { action: "kit.attack", to: { entity: "../slash-2" }, open: 4, close: 16 },
        },
      },
      {
        name: "stat-attack",
        components: {
          "og.Stat": { base: 2 },
        },
      },
      {
        name: "ability-dash",
        components: {
          "og.Ability": {
            action: "kit.dash",
            maxCharges: 2,
            charges: 2,
            rechargeTicks: 150,
            lockTicks: 16,
          },
        },
      },
      {
        name: "ability-shockwave",
        components: {
          "og.Ability": {
            action: "kit.shockwave",
            maxCharges: 1,
            charges: 1,
            rechargeTicks: 210,
            lockTicks: 24,
          },
        },
      },
    ],
  },
});
