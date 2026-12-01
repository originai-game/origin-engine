import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "hurdle",
    model: ref("base/kit/hurdle-model"),
    components: {
      "og.Collider": { shape: "box", size: [1.9, 0.68, 0.38], sensor: true },
    },
  },
});
