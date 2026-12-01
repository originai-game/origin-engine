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
        kind: "consumable",
        maxStack: 8,
        healTicks: 180,
        attackBonus: 0,
        healthBonus: 0,
      },
    },
    {
      id: "elixir",
      values: {
        nameKey: "kit.rpg.item.elixir",
        icon: "potion",
        rarity: "rare",
        kind: "consumable",
        maxStack: 4,
        healTicks: 240,
        attackBonus: 0,
        healthBonus: 0,
      },
    },
    {
      id: "blade",
      values: {
        nameKey: "kit.rpg.item.blade",
        icon: "sword",
        rarity: "uncommon",
        kind: "weapon",
        maxStack: 1,
        healTicks: 0,
        attackBonus: 2,
        healthBonus: 0,
      },
    },
    {
      id: "charm",
      values: {
        nameKey: "kit.rpg.item.charm",
        icon: "gem",
        rarity: "rare",
        kind: "charm",
        maxStack: 1,
        healTicks: 0,
        attackBonus: 0,
        healthBonus: 2,
      },
    },
  ],
});
