import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    components: {
      "og.Sprite": { width: 0.7, height: 0.9, color: [0.2, 0.66, 0.9] },
      "og.RigidBody": { kind: "kinematic" },
      "og.Collider": { shape: "box", size: [0.7, 0.85, 1] },
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { invulnerableTicks: 36 },
      "og.HurtVolume": { shape: "box", size: [0.8, 0.9, 1], team: 1 },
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
          "og.Transform": { position: [0, 0.95, 0] },
          "og.HitVolume": { shape: "box", size: [1.4, 1.4, 1.0], team: 1 },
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
