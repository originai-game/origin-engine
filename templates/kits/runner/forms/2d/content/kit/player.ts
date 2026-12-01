import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    components: {
      "og.Sprite": { width: 0.62, height: 1.12, color: [0.16, 0.54, 0.92] },
      "og.Collider": { shape: "capsule", radius: 0.28, height: 0.56 },
      "og.PlatformerController": {
        maxSpeed: 6.5,
        acceleration: 82,
        deceleration: 82,
        airAcceleration: 62,
        airDeceleration: 30,
        jumpHeight: 3.1,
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
