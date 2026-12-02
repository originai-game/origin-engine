import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "spikes",
    model: ref("base/kit/spikes-model"),
    components: {
      "og.Collider": { shape: "box", size: [0.92, 0.28, 2.6], sensor: true },
    },
  },
});
