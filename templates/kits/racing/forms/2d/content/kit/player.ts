import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "player",
    components: {
      "og.RigidBody": {
        kind: "dynamic",
        mass: 900,
        gravityScale: 0,
        linearDamping: 0,
        angularDamping: 0,
        lock: 32,
        canSleep: false,
      },
      "og.Collider": {
        shape: "box",
        size: [1.55, 2.35, 1],
        friction: 0.04,
        restitution: 0.12,
        layers: 2,
        mask: 13,
      },
    },
    children: [
      {
        name: "body",
        components: {
          "og.Transform": { position: [0, 0, 0.2] },
        },
        children: [
          { name: "tyre-fl", components: { "og.Transform": { position: [-0.74, 0.78, 0] }, "og.Sprite": { width: 0.34, height: 0.62, color: [0.08, 0.09, 0.11] } } },
          { name: "tyre-fr", components: { "og.Transform": { position: [0.74, 0.78, 0] }, "og.Sprite": { width: 0.34, height: 0.62, color: [0.08, 0.09, 0.11] } } },
          { name: "tyre-rl", components: { "og.Transform": { position: [-0.76, -0.78, 0] }, "og.Sprite": { width: 0.36, height: 0.66, color: [0.08, 0.09, 0.11] } } },
          { name: "tyre-rr", components: { "og.Transform": { position: [0.76, -0.78, 0] }, "og.Sprite": { width: 0.36, height: 0.66, color: [0.08, 0.09, 0.11] } } },
          { name: "chassis", components: { "og.Transform": { position: [0, 0, 0.05] }, "og.Sprite": { width: 1.18, height: 2.15, color: [0.10, 0.70, 0.96] } } },
          { name: "nose", components: { "og.Transform": { position: [0, 1.18, 0.06] }, "og.Sprite": { width: 1.44, height: 0.34, color: [0.98, 0.78, 0.16] } } },
          { name: "stripe", components: { "og.Transform": { position: [0, 0.12, 0.08] }, "og.Sprite": { width: 0.26, height: 2.1, color: [0.98, 0.78, 0.16] } } },
          { name: "helmet", components: { "og.Transform": { position: [0, -0.1, 0.1] }, "og.Sprite": { width: 0.46, height: 0.46, color: [0.12, 0.20, 0.32] } } },
          { name: "wing", components: { "og.Transform": { position: [0, -1.08, 0.1] }, "og.Sprite": { width: 1.54, height: 0.36, color: [0.98, 0.78, 0.16] } } },
        ],
      },
    ],
  },
});
