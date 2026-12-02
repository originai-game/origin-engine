import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    components: {
      "og.Collider": { shape: "capsule", radius: 0.28, height: 0.56 },
      "og.PlatformerController": {
        maxSpeed: 7.0,
        acceleration: 86,
        deceleration: 86,
        airAcceleration: 64,
        airDeceleration: 30,
        jumpHeight: 3.15,
        timeToApex: 0.34,
        fallGravity: 1.9,
        jumpCut: 2.5,
        apexGravity: 0.6,
        apexThreshold: 1.5,
        coyoteTime: 0.14,
        jumpBuffer: 0.14,
        airJumps: 1,
        wallJumps: false,
        cornerCorrection: 0.15,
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
        name: "visual",
        components: {
          "og.Transform": { position: [0, 0, 0] },
        },
        children: [
          {
            name: "torso",
            components: {
              "og.Transform": { position: [0, 0.02, 0.02] },
              "og.Sprite": { width: 0.48, height: 0.52, color: [0.16, 0.54, 0.92] },
            },
          },
          {
            name: "chest-stripe",
            components: {
              "og.Transform": { position: [0.10, 0.06, 0.05] },
              "og.Sprite": { width: 0.16, height: 0.28, color: [0.94, 0.97, 1.0] },
            },
          },
          {
            name: "pack",
            components: {
              "og.Transform": { position: [-0.26, 0.05, 0.01] },
              "og.Sprite": { width: 0.18, height: 0.34, color: [0.98, 0.78, 0.22] },
            },
          },
          {
            name: "head",
            components: {
              "og.Transform": { position: [0.02, 0.42, 0.03] },
              "og.Sprite": { width: 0.34, height: 0.30, color: [0.94, 0.96, 0.99] },
            },
          },
          {
            name: "visor",
            components: {
              "og.Transform": { position: [0.13, 0.44, 0.06] },
              "og.Sprite": { width: 0.18, height: 0.12, color: [0.10, 0.18, 0.28] },
            },
          },
          {
            name: "leg-f",
            components: {
              "og.Transform": { position: [0.11, -0.38, 0.03] },
              "og.Sprite": { width: 0.18, height: 0.36, color: [0.90, 0.94, 0.98] },
            },
          },
          {
            name: "leg-b",
            components: {
              "og.Transform": { position: [-0.11, -0.38, 0.01] },
              "og.Sprite": { width: 0.18, height: 0.36, color: [0.70, 0.78, 0.88] },
            },
          },
        ],
      },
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
