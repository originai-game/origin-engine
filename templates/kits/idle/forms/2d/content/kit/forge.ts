import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "forge",
    components: {
      "og.Sprite": { width: 1.55, height: 1.55, color: [0.78, 0.46, 0.20], layer: 1 },
    },
    children: [
      {
        name: "core",
        components: {
          "og.Transform": { position: [0, 0, 0.04], quaternion: [0, 0, 0.382683, 0.92388] },
          "og.Sprite": { width: 0.92, height: 0.92, color: [1.0, 0.78, 0.22], layer: 3 },
        },
        children: [
          {
            name: "heart",
            components: {
              "og.Transform": { position: [0, 0, 0.01] },
              "og.Sprite": { width: 0.44, height: 0.44, color: [1.0, 0.95, 0.72], layer: 4 },
            },
          },
        ],
      },
      {
        name: "halo",
        components: {
          "og.Transform": { position: [0, 0, 0.03] },
          "og.Sprite": { width: 2.05, height: 0.16, color: [0.24, 0.90, 1.0], layer: 2 },
        },
        children: [
          {
            name: "bar-v",
            components: {
              "og.Transform": { position: [0, 0, 0] },
              "og.Sprite": { width: 0.16, height: 2.05, color: [0.24, 0.90, 1.0], layer: 2 },
            },
          },
        ],
      },
      {
        name: "stat-production",
        components: {
          "og.Stat": { base: 0 },
        },
      },
      {
        name: "stat-click",
        components: {
          "og.Stat": { base: 2 },
        },
      },
      {
        name: "ability-overdrive",
        components: {
          "og.Ability": {
            action: "kit.overdrive",
            maxCharges: 1,
            charges: 1,
            rechargeTicks: 300,
            lockTicks: 30,
          },
        },
      },
    ],
  },
});
