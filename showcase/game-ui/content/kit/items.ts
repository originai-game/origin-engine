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
    { id: "buckler", values: { nameKey: "village.item.buckler", icon: "shield", rarity: "uncommon", kind: "shield", maxStack: 1, healTicks: 0, attackBonus: 0, healthBonus: 1 } },
    { id: "bread", values: { nameKey: "village.item.bread", icon: "apple", rarity: "common", kind: "consumable", maxStack: 8, healTicks: 90, attackBonus: 0, healthBonus: 0 } },
    { id: "lantern", values: { nameKey: "village.item.lantern", icon: "fire", rarity: "common", kind: "tool", maxStack: 1, healTicks: 0, attackBonus: 0, healthBonus: 0 } },
    { id: "map", values: { nameKey: "village.item.map", icon: "map", rarity: "rare", kind: "tool", maxStack: 1, healTicks: 0, attackBonus: 0, healthBonus: 0 } },
    { id: "key", values: { nameKey: "village.item.key", icon: "key", rarity: "epic", kind: "tool", maxStack: 1, healTicks: 0, attackBonus: 0, healthBonus: 0 } },
    { id: "ember", values: { nameKey: "village.item.ember", icon: "star", rarity: "legendary", kind: "tool", maxStack: 3, healTicks: 0, attackBonus: 0, healthBonus: 0 } },
  ],
});
