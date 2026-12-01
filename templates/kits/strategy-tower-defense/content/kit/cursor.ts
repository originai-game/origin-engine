import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-cursor",
    model: ref("base/kit/cursor-model"),
  },
});
