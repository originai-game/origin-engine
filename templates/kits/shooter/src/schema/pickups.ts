import { defineComponent, str, u32 } from "@origingame/engine/schema";

export const SupplyRow = defineComponent("SupplyRow", {
  nameKey: str(48),
  kind: str(16),
  glyph: str(24),
  rarity: str(16),
  maxStack: u32(8),
  healAmount: u32(0),
  ammoPacks: u32(0),
});
