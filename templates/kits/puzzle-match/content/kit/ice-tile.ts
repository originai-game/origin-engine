import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "ice-tile",
    model: ref("base/kit/ice-tile-model"),
  },
});
