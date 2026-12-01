import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-keep",
    model: ref("base/kit/keep-model"),
    components: {
      "og.Health": { value: 8, max: 8 },
    },
  },
});
