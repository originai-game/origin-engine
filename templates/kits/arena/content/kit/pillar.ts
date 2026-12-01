import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "pillar",
    model: ref("base/kit/pillar-model"),
    components: {
      "og.Collider": { shape: "box", size: [1.35, 3.0, 1.35], offset: [0, 1.5, 0], layers: 1 },
    },
  },
});
