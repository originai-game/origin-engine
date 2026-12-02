import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-hero",
    model: ref("base/kit/hero-model"),
    components: {
      "og.Health": { value: 40, max: 40 },
      "og.Hurt": { invulnerableTicks: 0, staggerTicks: 0 },
    },
    children: [
      {
        name: "stat-energy",
        components: { "og.Stat": { base: 3 } },
      },
      {
        name: "stat-strength",
        components: { "og.Stat": { base: 0 } },
      },
    ],
  },
});
