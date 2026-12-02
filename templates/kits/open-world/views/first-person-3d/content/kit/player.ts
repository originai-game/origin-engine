import { file } from "@origingame/engine/author";

// First-person view omits the torso mesh so the eye camera never clips the explorer body.
export default file.prefab({
  entity: {
    name: "player",
    components: {
      "og.Collider": { shape: "capsule", radius: 0.35, height: 0.8 },
      "og.CharacterController": { jumpSpeed: 0, gravityScale: 1, stepHeight: 0.25, snapDistance: 0.1, pushBodies: false },
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { invulnerableTicks: 42 },
      "og.HurtVolume": { shape: "box", size: [0.8, 1.4, 0.8], team: 1 },
      "og.Perceivable": { team: 1, eyeHeight: 0.45 },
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
