import { file } from "@origingame/engine/author";

export default file.table({
  record: "SupplyRow",
  rows: [
    {
      id: "ammo",
      values: {
        nameKey: "kit.shooter.supply.ammo",
        kind: "ammo",
        glyph: "bolt",
        rarity: "common",
        maxStack: 8,
        healAmount: 0,
        ammoPacks: 1,
      },
    },
    {
      id: "medkit",
      values: {
        nameKey: "kit.shooter.supply.medkit",
        kind: "medkit",
        glyph: "heart",
        rarity: "rare",
        maxStack: 8,
        healAmount: 2,
        ammoPacks: 0,
      },
    },
  ],
});
