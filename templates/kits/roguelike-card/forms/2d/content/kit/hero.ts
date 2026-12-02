import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "kit-hero",
    components: {
      "og.Sprite": { width: 1.05, height: 1.25, color: [0.22, 0.58, 0.9], layer: 2 },
      "og.Health": { value: 40, max: 40 },
      "og.Hurt": { invulnerableTicks: 0, staggerTicks: 0 },
    },
    children: [
      {
        name: "crest",
        components: {
          "og.Transform": { position: [0, 0.72, 0.1] },
          "og.Sprite": { width: 0.54, height: 0.48, color: [0.94, 0.78, 0.3], layer: 3 },
        },
      },
      {
        name: "shield",
        components: {
          "og.Transform": { position: [0.58, -0.05, 0.2] },
          "og.Sprite": { width: 0.32, height: 0.92, color: [0.92, 0.76, 0.28], layer: 4 },
        },
      },
      {
        name: "blade",
        components: {
          "og.Transform": { position: [0.76, 0.34, 0.2] },
          "og.Sprite": { width: 0.78, height: 0.18, color: [0.88, 0.92, 0.98], layer: 4 },
        },
      },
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
