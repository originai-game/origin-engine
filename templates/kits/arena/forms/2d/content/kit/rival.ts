import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "rival",
    components: {
      "og.Sprite": { width: 0.95, height: 0.95, color: [0.84, 0.22, 0.22] },
      "og.Health": { value: 3, max: 3 },
      "og.Hurt": { knockback: 4.5 },
      "og.HurtVolume": { shape: "box", size: [1.15, 1.15, 1], team: 2 },
      "og.Collider": { shape: "box", size: [1.15, 1.15, 1], sensor: true, layers: 2 },
      "og.Perception": {
        sight: 26,
        fov: 360,
        eyeHeight: 0,
        occlude: true,
        occluderMask: 1,
        hearing: 18,
        memory: 4,
        team: 2,
      },
      "og.NavAgent": {
        speed: 2.35,
        acceleration: 18,
        radius: 0.45,
        stopDistance: 0.95,
        slowRadius: 1.2,
        repathTicks: 12,
        repathDistance: 0.35,
        smooth: true,
        faceMovement: false,
        drive: true,
      },
      "og.Steering": {
        seek: 1,
        separation: 1.5,
        separationRadius: 1.35,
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
    children: [
      {
        name: "visor",
        components: {
          "og.Transform": { position: [0, 0.14, 0.1] },
          "og.Sprite": { width: 0.44, height: 0.18, color: [1.0, 0.72, 0.2] },
        },
      },
    ],
  },
});
