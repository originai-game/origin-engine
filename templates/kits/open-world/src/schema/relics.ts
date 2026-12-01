import { defineComponent, str, u32 } from "@origingame/engine/schema";

export const RelicRow = defineComponent("RelicRow", {
  nameKey: str(48),
  icon: str(24),
  rarity: str(16),
  maxStack: u32(8),
  points: u32(150),
});
