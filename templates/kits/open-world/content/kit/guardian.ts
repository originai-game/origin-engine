import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "guardian",
    model: ref("base/kit/guardian-model"),
    components: {
      "og.Health": { value: 4, max: 4 },
      "og.Hurt": { invulnerableTicks: 12 },
      "og.HurtVolume": { shape: "box", size: [1.1, 1.6, 1.1], offset: [0, 0.8, 0], team: 2 },
      "og.Collider": { shape: "box", size: [1.1, 1.6, 1.1], offset: [0, 0.8, 0], sensor: true, layers: 2 },
      "og.Perception": {
        sight: 10.5,
        fov: 260,
        eyeHeight: 1.0,
        occlude: true,
        occluderMask: 1,
        hearing: 8.5,
        memory: 3.5,
        team: 2,
      },
      "og.NavAgent": {
        nav: ref("base/kit/world-nav"),
        speed: 2.2,
        acceleration: 14,
        radius: 0.45,
        stopDistance: 0.35,
        slowRadius: 1.0,
        repathTicks: 15,
        repathDistance: 0.4,
        smooth: true,
        faceMovement: true,
        turnSpeed: 7,
        drive: true,
      },
      "og.Steering": {
        seek: 1,
        separation: 1.2,
        separationRadius: 1.2,
        avoidance: 0.4,
        avoidDistance: 1.2,
        avoidMask: 1,
      },
      "og.AiAgent": {
        behaviour: ref("base/kit/guardian-ruins-ai"),
        active: true,
        thinkEveryTicks: 1,
      },
    },
  },
});
