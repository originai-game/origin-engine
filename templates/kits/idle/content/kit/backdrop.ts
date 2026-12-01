import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    model: ref("base/kit/island-model"),
    components: {
      "og.Transform": { position: [0, 0, 0] },
    },
  },
});
