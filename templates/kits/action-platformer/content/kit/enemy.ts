import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "enemy",
    model: ref("base/kit/enemy-model"),
    components: {
      "og.Health": { value: 2, max: 2 },
      "og.HurtVolume": { shape: "box", size: [0.95, 1.0, 0.95], team: 2 },
      "og.AiAgent": { behaviour: ref("base/kit/sentinel-ai"), active: true },
      "og.Perception": { sight: 4.5, fov: 360, eyeHeight: 0.25, occlude: true, team: 2, memory: 0.6 },
      "og.NavAgent": { speed: 1.8, acceleration: 24, stopDistance: 0.12, slowRadius: 0.25, repathTicks: 10, repathDistance: 0.25 },
    },
  },
});
