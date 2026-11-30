import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    model: ref("base/kit/hero-model"),
    components: {
      "og.Collider": { shape: "capsule", radius: 0.35, height: 0.75 },
      "og.CharacterController": { jumpSpeed: 0, gravityScale: 1, stepHeight: 0.25, snapDistance: 0.1, pushBodies: false },
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { invulnerableTicks: 36 },
      "og.HurtVolume": { shape: "box", size: [0.8, 1.4, 0.8], team: 1 },
      "og.Interactor": { action: "kit.interact", range: 2.5, cone: 0, sight: false, rule: "nearest" },
      "og.Container": { slots: 8, stack: "maxStack" },
      "og.Collector": {},
      "og.Attack": {
        starters: [{ entity: "to-strike" }],
        volumes: [{ entity: "blade" }],
      },
    },
    children: [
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
          "og.AttackMove": { startup: 3, active: 6, recovery: 10, damage: 2, volumes: 1 },
        },
      },
      {
        name: "to-strike",
        components: {
          "og.AttackLink": { action: "kit.attack", to: { entity: "../strike" } },
        },
      },
    ],
  },
});
