import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "rival-1",
    model: ref("base/kit/kart-rival1-model"),
    components: {
      "og.RigidBody": { kind: "kinematic" },
      "og.Collider": { shape: "box", size: [1.5, 0.65, 2.55], friction: 0.05, restitution: 0.15, layers: 4 },
      "og.PathFollower": { speed: 19.5, loop: true, align: true, playing: false },
    },
  },
});
