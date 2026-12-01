import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "extractor",
    model: ref("base/kit/extractor-model"),
    children: [
      {
        name: "piston",
        model: ref("base/kit/extractor-piston-model"),
        components: {
          "og.Transform": { position: [0, 1.05, 0] },
        },
      },
    ],
  },
});
