import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    components: {
      "og.Sprite": { width: 0.6, height: 1.0, color: [0.18, 0.76, 0.94] },
      "og.Collider": { shape: "box", size: [0.55, 1.0, 0.6] },
      "og.PlatformerController": {
        maxSpeed: 5.0,
        acceleration: 68,
        deceleration: 78,
        airAcceleration: 46,
        airDeceleration: 28,
        jumpHeight: 2.8,
        timeToApex: 0.34,
        fallGravity: 1.8,
        jumpCut: 2.4,
        apexGravity: 0.6,
        apexThreshold: 1.5,
        coyoteTime: 0.14,
        jumpBuffer: 0.14,
        wallJumps: true,
        wallCoyoteTime: 0.14,
        wallSlideSpeed: 2.6,
        wallJump: [7.2, 12.2],
        wallJumpLock: 0.12,
        cornerCorrection: 0.15,
        snapDistance: 0.1,
        pushBodies: false,
      },
      "og.Health": { value: 5, max: 5 },
      "og.Hurt": { invulnerableTicks: 40 },
      "og.HurtVolume": { shape: "box", size: [0.65, 1.0, 0.8], team: 1 },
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
          "og.Transform": { position: [0.85, 0.05, 0] },
          "og.HitVolume": { shape: "box", size: [1.25, 1.0, 1.0], team: 1 },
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
