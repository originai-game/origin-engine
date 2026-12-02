import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "track",
    model: ref("base/kit/track-model"),
    components: {
      "og.Collider": { shape: "box", size: [9.0, 0.5, 20.4], offset: [0, -0.25, -10] },
    },
  },
});
