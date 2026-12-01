import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "pad",
    model: ref("base/kit/pad-model"),
  },
});
