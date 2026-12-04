import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    components: {
      "og.Collider": { shape: "capsule", radius: 0.35, height: 0.75 },
      "og.CharacterController": { jumpSpeed: 0, gravityScale: 1, stepHeight: 0.25, snapDistance: 0.1, pushBodies: false },
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { invulnerableTicks: 36 },
      "og.HurtVolume": { shape: "box", size: [0.8, 1.4, 0.8], team: 1 },
      "og.Perceivable": { team: 1, eyeHeight: 0.9 },
      "og.Interactor": { action: "kit.interact", range: 2.5, cone: 0, sight: false, rule: "nearest" },
      "og.Container": { slots: 24, stack: "maxStack" },
      "og.Collector": {},
      "og.Attack": {
        starters: [{ entity: "to-strike" }],
        volumes: [{ entity: "blade" }],
      },
    },
    children: [
      {
        name: "body",
        model: ref("base/models/characters/knight"),
        components: { "og.Transform": { position: [0, -0.72, 0], quaternion: [0, 1, 0, 0], scale: [0.62, 0.62, 0.62] } },
      },
      {
        name: "blade",
        components: {
          "og.Transform": { position: [0, 0.1, -1.0] },
          "og.HitVolume": { shape: "box", size: [1.4, 1.1, 1.4], team: 1 },
        },
      },
      {
        name: "strike",
        components: {
          "og.AttackMove": { startup: 3, active: 6, recovery: 10, damage: 3, volumes: 1 },
        },
      },
      {
        name: "to-strike",
        components: {
          "og.AttackLink": { action: "kit.attack", to: { entity: "../strike" } },
        },
      },
      {
        name: "stat-attack",
        components: {
          "og.Stat": { base: 1 },
        },
      },
      {
        name: "stat-max-health",
        components: {
          "og.Stat": { base: 6 },
        },
      },
      {
        name: "stat-mana",
        components: {
          "og.Stat": { base: 100 },
        },
      },
      {
        name: "mod-blade",
        components: {
          "og.Modifier": { stat: { entity: "../stat-attack" }, op: "add", amount: 2 },
        },
      },
      {
        name: "ability-cleave",
        components: {
          "og.Ability": {
            action: "kit.cleave",
            maxCharges: 2,
            charges: 2,
            rechargeTicks: 180,
            lockTicks: 24,
            pool: { entity: "../stat-mana" },
            cost: 25,
          },
        },
      },
      {
        name: "ability-ward",
        components: {
          "og.Ability": {
            action: "kit.ward",
            maxCharges: 1,
            charges: 1,
            rechargeTicks: 240,
            lockTicks: 24,
            pool: { entity: "../stat-mana" },
            cost: 30,
          },
        },
      },
    ],
  },
});
