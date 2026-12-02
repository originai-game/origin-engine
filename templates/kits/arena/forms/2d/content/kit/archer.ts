import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "archer",
    components: {
      "og.Sprite": { width: 0.86, height: 0.86, color: [0.16, 0.58, 0.44] },
      "og.Health": { value: 3, max: 3 },
      "og.Hurt": { knockback: 4.0 },
      "og.HurtVolume": { shape: "box", size: [1.05, 1.05, 1], team: 2 },
      "og.Collider": { shape: "box", size: [1.05, 1.05, 1], sensor: true, layers: 2 },
      "og.Perception": {
        sight: 28,
        fov: 360,
        eyeHeight: 0,
        occlude: true,
        occluderMask: 1,
        hearing: 20,
        memory: 4,
        team: 2,
      },
      "og.NavAgent": {
        speed: 2.15,
        acceleration: 18,
        radius: 0.42,
        stopDistance: 4.8,
        slowRadius: 5.4,
        repathTicks: 14,
        repathDistance: 0.45,
        smooth: true,
        faceMovement: false,
        drive: true,
      },
      "og.Steering": {
        seek: 1,
        separation: 1.6,
        separationRadius: 1.5,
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
        name: "bow",
        components: {
          "og.Transform": { position: [0.24, 0.16, 0.1] },
          "og.Sprite": { width: 0.24, height: 0.56, color: [0.94, 0.78, 0.28] },
        },
      },
    ],
  },
});
