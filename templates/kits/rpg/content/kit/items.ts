import { file } from "@origingame/engine/author";

export default file.table({
  record: "ItemRow",
  rows: [
    {
      id: "herb",
      values: {
        nameKey: "kit.rpg.item.herb",
        icon: "leaf",
        rarity: "common",
        maxStack: 8,
        healTicks: 180,
      },
    },
    {
      id: "elixir",
      values: {
        nameKey: "kit.rpg.item.elixir",
        icon: "potion",
        rarity: "rare",
        maxStack: 4,
        healTicks: 240,
      },
    },
    {
      id: "blade",
      values: {
        nameKey: "kit.rpg.item.blade",
        icon: "sword",
        rarity: "uncommon",
        maxStack: 1,
        healTicks: 0,
      },
    },
  ],
});
