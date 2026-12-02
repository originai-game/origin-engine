import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-range-ring",
    model: ref("base/kit/range-ring-model"),
    components: {
      "og.Model": {
        tint: [0.35, 0.85, 1.0],
        castShadow: false,
        receiveShadow: false,
      },
    },
  },
});
