import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "beat-bar",
    model: ref("base/kit/beat-bar-model"),
  },
});
