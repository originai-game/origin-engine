import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "forge",
    model: ref("base/kit/forge-model"),
    children: [
      {
        name: "core",
        model: ref("base/kit/forge-core-model"),
        components: {
          "og.Transform": { position: [0, 2.05, 0] },
        },
      },
      {
        name: "halo",
        model: ref("base/kit/forge-halo-model"),
        components: {
          "og.Transform": { position: [0, 2.05, 0] },
        },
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
