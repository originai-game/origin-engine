import { defineComponent, str, u32 } from "@origingame/engine/schema";

export const ArenaPickupRow = defineComponent("ArenaPickupRow", {
  nameKey: str(48),
  kind: str(16),
  icon: str(24),
  maxStack: u32(4),
  healAmount: u32(0),
  attackBonus: u32(0),
  durationTicks: u32(180),
  periodTicks: u32(60),
});
