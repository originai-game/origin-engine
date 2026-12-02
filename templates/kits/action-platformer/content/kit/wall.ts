import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "wall",
    model: ref("base/kit/wall-model"),
    components: {
      "og.Collider": { shape: "box", size: [0.55, 3.6, 3.4] },
    },
  },
});
