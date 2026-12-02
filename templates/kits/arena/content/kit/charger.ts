import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "charger",
    model: ref("base/kit/charger-model"),
    components: {
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { knockback: 2.2 },
      "og.HurtVolume": { shape: "box", size: [1.35, 1.8, 1.35], offset: [0, 0.9, 0], team: 2 },
      "og.Collider": { shape: "box", size: [1.35, 1.8, 1.35], offset: [0, 0.9, 0], sensor: true, layers: 2 },
      "og.Perception": {
        sight: 26,
        fov: 360,
        eyeHeight: 1.05,
        occlude: true,
        occluderMask: 1,
        hearing: 18,
        memory: 4,
        team: 2,
      },
      "og.NavAgent": {
        nav: ref("base/kit/arena-nav"),
        speed: 2.05,
        acceleration: 16,
        radius: 0.5,
        stopDistance: 1.15,
        slowRadius: 1.4,
        repathTicks: 12,
        repathDistance: 0.35,
        smooth: true,
        faceMovement: true,
        turnSpeed: 8,
        drive: true,
      },
      "og.Steering": {
        seek: 1,
        separation: 1.7,
        separationRadius: 1.55,
        avoidance: 0.5,
        avoidDistance: 1.4,
        avoidMask: 1,
      },
      "og.AiAgent": {
        behaviour: ref("base/kit/rival-ai"),
        active: false,
        thinkEveryTicks: 1,
      },
    },
  },
});
