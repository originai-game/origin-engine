import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "guardian",
    components: {
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { invulnerableTicks: 10 },
      "og.HurtVolume": { shape: "box", size: [1.15, 1.5, 1.15], offset: [0, 0.75, 0], team: 2 },
      "og.Collider": { shape: "box", size: [1.15, 1.5, 1.15], offset: [0, 0.75, 0], sensor: true, layers: 2 },
      "og.Perception": {
        sight: 6.2,
        fov: 300,
        eyeHeight: 1.0,
        occlude: true,
        occluderMask: 1,
        hearing: 6.0,
        memory: 3.0,
        team: 2,
      },
      "og.NavAgent": {
        nav: ref("base/kit/garden-nav"),
        speed: 2.15,
        acceleration: 14,
        radius: 0.45,
        stopDistance: 0.45,
        slowRadius: 1.0,
        repathTicks: 12,
        repathDistance: 0.35,
        smooth: true,
        faceMovement: true,
        turnSpeed: 8,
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
        name: "body",
        model: ref("base/models/characters/skeleton-warrior"),
        components: { "og.Transform": { scale: [0.78, 0.78, 0.78] } },
      },
    ],
  },
});
