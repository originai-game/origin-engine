import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "target",
    components: {
      "og.Sprite": { width: 0.9, height: 0.9, color: [0.9, 0.24, 0.26] },
      "og.Health": { value: 2, max: 2 },
      "og.HurtVolume": { shape: "box", size: [0.95, 0.95, 1], team: 2 },
      "og.Collider": { shape: "box", size: [0.95, 0.95, 1], sensor: true, layers: 2 },
      "og.Perception": {
        sight: 22,
        fov: 360,
        eyeHeight: 0,
        occlude: true,
        occluderMask: 1,
        hearing: 18,
        memory: 4,
        team: 2,
      },
      "og.NavAgent": {
        speed: 2.2,
        acceleration: 16,
        radius: 0.45,
        stopDistance: 0.35,
        slowRadius: 1.0,
        repathTicks: 15,
        repathDistance: 0.4,
        smooth: true,
        faceMovement: false,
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
