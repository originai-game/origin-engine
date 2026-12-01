import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "barrier",
    model: ref("base/kit/barrier-model"),
    components: {
      "og.Collider": { shape: "box", size: [1.95, 1.65, 0.56], sensor: true },
    },
  },
});
