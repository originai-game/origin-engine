import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    components: {
      "og.Sprite": { width: 0.78, height: 0.9, color: [0.16, 0.56, 0.84] },
      "og.RigidBody": { kind: "kinematic" },
      "og.Collider": { shape: "box", size: [0.72, 0.84, 1] },
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { invulnerableTicks: 34 },
      "og.HurtVolume": { shape: "box", size: [0.85, 0.95, 1], team: 1 },
      "og.Perceivable": { team: 1, eyeHeight: 0 },
      "og.Container": { slots: 4, stack: "maxStack" },
      "og.Collector": {},
      "og.Attack": {
        starters: [{ entity: "to-slash-1" }],
        volumes: [{ entity: "blade" }],
      },
    },
    children: [
      {
        name: "crest",
        components: {
          "og.Transform": { position: [0, 0.14, 0.1] },
          "og.Sprite": { width: 0.36, height: 0.32, color: [0.88, 0.68, 0.28] },
        },
      },
      {
        name: "blade",
        components: {
          "og.Transform": { position: [0, 1.05, 0] },
          "og.HitVolume": { shape: "box", size: [2.0, 1.75, 1.0], team: 1 },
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
