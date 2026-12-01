import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "enemy-2",
    model: ref("base/kit/enemy-warden-model"),
    components: {
      "og.Health": { value: 40, max: 40 },
      "og.Hurt": { invulnerableTicks: 0, staggerTicks: 0 },
    },
  },
});
