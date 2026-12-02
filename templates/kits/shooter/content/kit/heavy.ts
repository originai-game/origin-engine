import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "heavy",
    model: ref("base/kit/heavy-model"),
    components: {
      "og.Health": { value: 5, max: 5 },
      "og.HurtVolume": { shape: "box", size: [1.35, 1.8, 1.25], offset: [0, 0.9, 0], team: 2 },
      "og.Collider": { shape: "box", size: [1.35, 1.8, 1.25], offset: [0, 0.9, 0], sensor: true, layers: 2 },
      "og.Perception": {
        sight: 26,
        fov: 360,
        eyeHeight: 1.2,
        occlude: true,
        occluderMask: 1,
        hearing: 20,
        memory: 5,
        team: 2,
      },
      "og.NavAgent": {
        nav: ref("base/kit/arena-nav"),
        speed: 1.45,
        acceleration: 12,
        radius: 0.45,
        stopDistance: 0.4,
        slowRadius: 1.1,
        repathTicks: 15,
        repathDistance: 0.4,
        smooth: true,
        faceMovement: true,
        turnSpeed: 6,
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
