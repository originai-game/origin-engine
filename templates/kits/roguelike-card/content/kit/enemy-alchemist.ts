import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "enemy-1",
    model: ref("base/kit/enemy-alchemist-model"),
    components: {
      "og.Health": { value: 30, max: 30 },
      "og.Hurt": { invulnerableTicks: 0, staggerTicks: 0 },
    },
  },
});
