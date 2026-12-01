import { defineComponent, str, u32 } from "@origingame/engine/schema";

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
