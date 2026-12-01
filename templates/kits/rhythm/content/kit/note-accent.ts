import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "note-accent",
    model: ref("base/kit/note-accent-model"),
  },
});
