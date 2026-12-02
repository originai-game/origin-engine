import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "guardian",
    components: {
      "og.Sprite": { width: 1.0, height: 1.0, color: [0.85, 0.25, 0.28] },
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { invulnerableTicks: 10 },
      "og.HurtVolume": { shape: "box", size: [1.1, 1.1, 1], team: 2 },
      "og.Collider": { shape: "box", size: [1.1, 1.1, 1], sensor: true, layers: 2 },
      "og.Perception": {
        sight: 6.2,
        fov: 360,
        eyeHeight: 0,
        occlude: true,
        occluderMask: 1,
        hearing: 6.0,
        memory: 3.0,
        team: 2,
      },
      "og.NavAgent": {
        speed: 2.15,
        acceleration: 14,
        radius: 0.45,
        stopDistance: 0.45,
        slowRadius: 1.0,
        repathTicks: 12,
        repathDistance: 0.35,
        smooth: true,
        faceMovement: false,
        drive: true,
      },
      "og.Steering": {
        seek: 1,
        separation: 1.0,
        separationRadius: 1.2,
        avoidance: 0.4,
        avoidDistance: 1.2,
        avoidMask: 1,
      },
      "og.AiAgent": {
        behaviour: ref("base/kit/guardian-ai"),
        active: true,
        thinkEveryTicks: 1,
      },
    },
    children: [
      {
        name: "core",
        components: {
          "og.Transform": { position: [0, 0.16, 0.1] },
          "og.Sprite": { width: 0.46, height: 0.2, color: [1.0, 0.68, 0.2] },
        },
      },
    ],
  },
});
