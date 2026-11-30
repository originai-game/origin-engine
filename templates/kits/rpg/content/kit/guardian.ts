import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "guardian",
    model: ref("base/kit/guardian-model"),
    components: {
      "og.Health": { value: 4, max: 4 },
      "og.HurtVolume": { shape: "box", size: [1.1, 1.5, 1.1], team: 2 },
    },
  },
});
