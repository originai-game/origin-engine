import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "rival-2",
    model: ref("base/kit/kart-rival2-model"),
    components: {
      "og.RigidBody": { kind: "kinematic" },
      "og.Collider": { shape: "box", size: [1.5, 0.65, 2.55], friction: 0.05, restitution: 0.15, layers: 4 },
      "og.PathFollower": { speed: 17.8, loop: true, align: true, playing: false },
    },
  },
});
