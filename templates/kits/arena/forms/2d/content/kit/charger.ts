import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "charger",
    components: {
      "og.Sprite": { width: 1.18, height: 1.12, color: [0.26, 0.22, 0.3] },
      "og.Health": { value: 6, max: 6 },
      "og.Hurt": { knockback: 2.2 },
      "og.HurtVolume": { shape: "box", size: [1.3, 1.3, 1], team: 2 },
      "og.Collider": { shape: "box", size: [1.3, 1.3, 1], sensor: true, layers: 2 },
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
        speed: 2.05,
        acceleration: 16,
        radius: 0.5,
        stopDistance: 1.15,
        slowRadius: 1.4,
        repathTicks: 12,
        repathDistance: 0.35,
        smooth: true,
        faceMovement: false,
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
    children: [
      {
        name: "shield",
        components: {
          "og.Transform": { position: [0, 0.36, 0.1] },
          "og.Sprite": { width: 0.92, height: 0.28, color: [0.86, 0.54, 0.22] },
        },
      },
      {
        name: "horns",
        components: {
          "og.Transform": { position: [0, 0.06, 0.12] },
          "og.Sprite": { width: 0.54, height: 0.2, color: [0.98, 0.36, 0.2] },
        },
      },
    ],
  },
});
