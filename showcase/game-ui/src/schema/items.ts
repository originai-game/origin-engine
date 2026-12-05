import { TableRow, defineComponent, str, u32 } from "@origingame/engine/schema";

export const ItemRow = defineComponent("ItemRow", {
  nameKey: str(48),
  icon: str(24),
  rarity: str(16),
  kind: str(16),
  maxStack: u32(8),
  healTicks: u32(0),
  attackBonus: u32(0),
  healthBonus: u32(0),
});

/** A brew of the healer's cauldron: `count` of one item row made from `uses` of another. */
export const RecipeRow = defineComponent("RecipeRow", {
  name: str(48),
  input: TableRow(),
  uses: u32(),
  output: TableRow(),
  count: u32(),
});
