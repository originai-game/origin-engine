import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "special-bomb",
    model: ref("base/kit/special-bomb-model"),
  },
});
