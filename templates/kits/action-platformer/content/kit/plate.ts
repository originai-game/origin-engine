import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "plate",
    model: ref("base/kit/plate-model"),
    components: {
      "og.Toggle": { plate: true },
      "og.Collider": { shape: "box", size: [1.3, 0.4, 1.5], sensor: true },
    },
  },
});
