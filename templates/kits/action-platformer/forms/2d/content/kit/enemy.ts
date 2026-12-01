import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "enemy",
    components: {
      "og.Sprite": { width: 0.8, height: 0.85, color: [0.9, 0.25, 0.3] },
      "og.Health": { value: 2, max: 2 },
      "og.HurtVolume": { shape: "box", size: [0.9, 0.9, 1], team: 2 },
      "og.AiAgent": { behaviour: ref("base/kit/sentinel-ai"), active: true },
      "og.Perception": { sight: 4.5, fov: 360, eyeHeight: 0.25, occlude: true, team: 2, memory: 0.6 },
      "og.NavAgent": { speed: 1.8, acceleration: 24, stopDistance: 0.12, slowRadius: 0.25, repathTicks: 10, repathDistance: 0.25 },
    },
  },
});
