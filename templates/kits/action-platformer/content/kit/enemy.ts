import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "enemy",
    model: ref("base/kit/enemy-model"),
    components: {
      "og.Health": { value: 2, max: 2 },
      "og.HurtVolume": { shape: "box", size: [0.95, 1.0, 0.95], team: 2 },
    },
  },
});
