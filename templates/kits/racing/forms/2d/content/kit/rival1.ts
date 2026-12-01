import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "rival-1",
    components: {
      "og.RigidBody": { kind: "kinematic" },
      "og.Collider": { shape: "box", size: [1.5, 2.3, 1], friction: 0.05, restitution: 0.15, layers: 4 },
      "og.PathFollower": { speed: 19.5, loop: true, align: false, playing: false },
    },
    children: [
      {
        name: "body",
        components: { "og.Transform": { position: [0, 0, 0.18] } },
        children: [
          { name: "tyre-fl", components: { "og.Transform": { position: [-0.74, 0.78, 0] }, "og.Sprite": { width: 0.34, height: 0.62, color: [0.08, 0.09, 0.11] } } },
          { name: "tyre-fr", components: { "og.Transform": { position: [0.74, 0.78, 0] }, "og.Sprite": { width: 0.34, height: 0.62, color: [0.08, 0.09, 0.11] } } },
          { name: "tyre-rl", components: { "og.Transform": { position: [-0.76, -0.78, 0] }, "og.Sprite": { width: 0.36, height: 0.66, color: [0.08, 0.09, 0.11] } } },
          { name: "tyre-rr", components: { "og.Transform": { position: [0.76, -0.78, 0] }, "og.Sprite": { width: 0.36, height: 0.66, color: [0.08, 0.09, 0.11] } } },
          { name: "chassis", components: { "og.Transform": { position: [0, 0, 0.05] }, "og.Sprite": { width: 1.18, height: 2.15, color: [0.92, 0.18, 0.22] } } },
          { name: "nose", components: { "og.Transform": { position: [0, 1.18, 0.06] }, "og.Sprite": { width: 1.44, height: 0.34, color: [0.96, 0.96, 0.98] } } },
          { name: "stripe", components: { "og.Transform": { position: [0, 0.12, 0.08] }, "og.Sprite": { width: 0.26, height: 2.1, color: [0.96, 0.96, 0.98] } } },
          { name: "wing", components: { "og.Transform": { position: [0, -1.08, 0.1] }, "og.Sprite": { width: 1.54, height: 0.36, color: [0.96, 0.96, 0.98] } } },
        ],
      },
    ],
  },
});
