import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "step",
    model: ref("base/kit/step-model"),
    components: {
      "og.Collider": { shape: "box", size: [1.5, 0.38, 3.2] },
    },
  },
});
