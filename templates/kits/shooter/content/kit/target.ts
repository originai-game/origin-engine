import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "target",
    model: ref("base/kit/target-model"),
    components: {
      "og.Health": { value: 2, max: 2 },
      "og.HurtVolume": { shape: "box", size: [1.0, 1.6, 1.0], offset: [0, 0.8, 0], team: 2 },
      "og.Collider": { shape: "box", size: [1.0, 1.6, 1.0], offset: [0, 0.8, 0], sensor: true, layers: 2 },
      "og.Perception": {
        sight: 24,
        fov: 360,
        eyeHeight: 1.0,
        occlude: true,
        occluderMask: 1,
        hearing: 18,
        memory: 4,
        team: 2,
      },
      "og.NavAgent": {
        nav: ref("base/kit/arena-nav"),
        speed: 2.2,
        acceleration: 16,
        radius: 0.45,
        stopDistance: 0.35,
        slowRadius: 1.0,
        repathTicks: 15,
        repathDistance: 0.4,
        smooth: true,
        faceMovement: true,
        turnSpeed: 8,
        drive: true,
      },
      "og.Steering": {
        seek: 1,
        separation: 1.4,
        separationRadius: 1.3,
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
