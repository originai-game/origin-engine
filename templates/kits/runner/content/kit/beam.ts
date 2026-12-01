import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "beam",
    model: ref("base/kit/beam-model"),
    components: {
      "og.Collider": { shape: "box", size: [8.4, 0.76, 0.44], offset: [0, 1.32, 0], sensor: true },
    },
  },
});
