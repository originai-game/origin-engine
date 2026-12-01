import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "cover",
    model: ref("base/kit/cover-model"),
    components: {
      "og.Collider": { shape: "box", size: [2.6, 1.3, 0.75], layers: 1 },
    },
  },
});
