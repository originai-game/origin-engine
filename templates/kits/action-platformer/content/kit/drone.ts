import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "drone",
    model: ref("base/kit/drone-model"),
    components: {
      "og.Health": { value: 2, max: 2 },
      "og.HurtVolume": { shape: "box", size: [1.0, 0.8, 0.9], team: 2 },
    },
  },
});
