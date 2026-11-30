import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "ledge",
    model: ref("base/kit/ledge-model"),
    components: {
      "og.Collider": { shape: "box", size: [4.2, 0.8, 2.8] },
    },
  },
});
