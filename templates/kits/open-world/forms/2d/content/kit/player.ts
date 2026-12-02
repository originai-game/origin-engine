import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    components: {
      "og.Sprite": { width: 0.8, height: 0.9, color: [0.18, 0.64, 0.76] },
      "og.RigidBody": { kind: "kinematic" },
      "og.Collider": { shape: "box", size: [0.75, 0.85, 1] },
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { invulnerableTicks: 42 },
      "og.HurtVolume": { shape: "box", size: [0.85, 0.9, 1], team: 1 },
      "og.Perceivable": { team: 1, eyeHeight: 0 },
      "og.Interactor": { action: "kit.interact", range: 2.8, cone: 0, sight: false, rule: "nearest" },
      "og.Container": { slots: 6, stack: "maxStack" },
      "og.Collector": {},
    },
    children: [
      {
        name: "stat-stamina",
        components: {
          "og.Stat": { base: 100 },
        },
      },
      {
        name: "stat-speed",
        components: {
          "og.Stat": { base: 5.4 },
        },
      },
      {
        name: "stat-stamina-regen",
        components: {
          "og.Stat": { base: 22 },
        },
      },
      {
        name: "stat-max-health",
        components: {
          "og.Stat": { base: 6 },
        },
      },
      {
        name: "stat-pulse-range",
        components: {
          "og.Stat": { base: 4.5 },
        },
      },
      {
        name: "stat-pulse-damage",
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
            rechargeTicks: 120,
            lockTicks: 18,
            pool: { entity: "../stat-stamina" },
            cost: 25,
          },
        },
      },
      {
        name: "ability-pulse",
        components: {
          "og.Ability": {
            action: "kit.pulse",
            maxCharges: 2,
            charges: 2,
            rechargeTicks: 75,
            lockTicks: 16,
            pool: { entity: "../stat-stamina" },
            cost: 20,
          },
        },
      },
    ],
  },
});
