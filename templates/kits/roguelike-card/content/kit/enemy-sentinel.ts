import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "enemy-0",
    model: ref("base/kit/enemy-sentinel-model"),
    components: {
      "og.Health": { value: 24, max: 24 },
      "og.Hurt": { invulnerableTicks: 0, staggerTicks: 0 },
    },
  },
});
