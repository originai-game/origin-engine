import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "target",
    model: ref("base/kit/target-model"),
    components: {
      "og.Health": { value: 2, max: 2 },
      "og.HurtVolume": { shape: "box", size: [1.0, 1.5, 1.0], team: 2 },
      "og.Collider": { shape: "box", size: [1.0, 1.5, 1.0], sensor: true, layers: 2 },
    },
  },
});
