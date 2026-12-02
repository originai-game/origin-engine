import { file } from "@origingame/engine/author";

export default file.table({
  record: "UpgradeRow",
  rows: [
    {
      id: "reinforced-hammer",
      values: {
        nameKey: "kit.idle.upg.hammer",
        descKey: "kit.idle.upg.hammerDesc",
        icon: "sword",
        baseCost: 15,
        costGrowth: 2.2,
        targetStat: "click",
        modOp: "add",
        modAmount: 2,
        maxLevel: 3,
      },
    },
    {
      id: "gear-tuning",
      values: {
        nameKey: "kit.idle.upg.gears",
        descKey: "kit.idle.upg.gearsDesc",
        icon: "star",
        baseCost: 40,
        costGrowth: 2.3,
        targetStat: "production",
        modOp: "percent",
        modAmount: 0.5,
        maxLevel: 3,
      },
    },
    {
      id: "aether-prism",
      values: {
        nameKey: "kit.idle.upg.prism",
        descKey: "kit.idle.upg.prismDesc",
        icon: "crown",
        baseCost: 120,
        costGrowth: 2.5,
        targetStat: "production",
        modOp: "multiply",
        modAmount: 0.5,
        maxLevel: 2,
      },
    },
    {
      id: "wind-linkage",
      values: {
        nameKey: "kit.idle.upg.synergy",
        descKey: "kit.idle.upg.synergyDesc",
        icon: "bolt",
        baseCost: 75,
        costGrowth: 2.2,
        targetStat: "synergy",
        modOp: "percent",
        modAmount: 0.15,
        maxLevel: 3,
      },
    },
  ],
});
