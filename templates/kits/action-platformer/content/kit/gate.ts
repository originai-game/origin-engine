import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "gate",
    model: ref("base/kit/gate-model"),
    components: {
      "og.Collider": { shape: "box", size: [0.45, 2.2, 3.2] },
    },
  },
});
