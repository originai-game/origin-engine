import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-hero",
    model: ref("base/kit/hero-model"),
    components: {
      "og.Health": { value: 40, max: 40 },
      "og.Hurt": { invulnerableTicks: 0, staggerTicks: 0 },
    },
  },
});
