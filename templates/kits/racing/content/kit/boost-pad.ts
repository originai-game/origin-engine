import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "boost-pad",
    model: ref("base/kit/boost-pad-model"),
    components: {
      "og.Collider": { shape: "box", size: [3.4, 1.8, 4.2], sensor: true, layers: 8 },
    },
  },
});
