import { file } from "@origingame/engine/author";

export default file.table({
  record: "GeneratorRow",
  rows: [
    {
      id: "windmill",
      values: {
        nameKey: "kit.idle.gen.windmill",
        icon: "bolt",
        slotPrefix: "windmill",
        baseCost: 10,
        costGrowth: 1.45,
        baseRate: 2,
        maxSlots: 3,
      },
    },
    {
      id: "extractor",
      values: {
        nameKey: "kit.idle.gen.extractor",
        icon: "gear",
        slotPrefix: "extractor",
        baseCost: 35,
        costGrowth: 1.5,
        baseRate: 7,
        maxSlots: 3,
      },
    },
    {
      id: "conduit",
      values: {
        nameKey: "kit.idle.gen.conduit",
        icon: "gem",
        slotPrefix: "conduit",
        baseCost: 90,
        costGrowth: 1.55,
        baseRate: 20,
        maxSlots: 3,
      },
    },
  ],
});
