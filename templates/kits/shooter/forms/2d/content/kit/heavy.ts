import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "heavy",
    components: {
      "og.Sprite": { width: 1.22, height: 1.22, color: [0.56, 0.24, 0.86] },
      "og.Health": { value: 5, max: 5 },
      "og.HurtVolume": { shape: "box", size: [1.28, 1.28, 1], team: 2 },
      "og.Collider": { shape: "box", size: [1.28, 1.28, 1], sensor: true, layers: 2 },
      "og.Perception": {
        sight: 24,
        fov: 360,
        eyeHeight: 0,
        occlude: true,
        occluderMask: 1,
        hearing: 20,
        memory: 5,
        team: 2,
      },
      "og.NavAgent": {
        speed: 1.45,
        acceleration: 12,
        radius: 0.45,
        stopDistance: 0.4,
        slowRadius: 1.1,
        repathTicks: 15,
        repathDistance: 0.4,
        smooth: true,
        faceMovement: false,
        drive: true,
      },
      "og.Steering": {
        seek: 1,
        separation: 1.6,
        separationRadius: 1.5,
        avoidance: 0.5,
        avoidDistance: 1.5,
        avoidMask: 1,
      },
      "og.AiAgent": {
        behaviour: ref("base/kit/enemy-ai"),
        active: false,
        thinkEveryTicks: 1,
      },
    },
  },
});
