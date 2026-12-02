import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "special-color",
    model: ref("base/kit/special-color-model"),
  },
});
