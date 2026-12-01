import { defineComponent, f32, str, u32 } from "@origingame/engine/schema";

export const GeneratorRow = defineComponent("GeneratorRow", {
  nameKey: str(48),
  icon: str(24),
  slotPrefix: str(24),
  baseCost: f32(10),
  costGrowth: f32(1.45),
  baseRate: f32(2),
  maxSlots: u32(3),
});

export const UpgradeRow = defineComponent("UpgradeRow", {
  nameKey: str(48),
  descKey: str(48),
  icon: str(24),
  baseCost: f32(15),
  costGrowth: f32(2.2),
  targetStat: str(24),
  modOp: str(16),
  modAmount: f32(1),
  maxLevel: u32(3),
});
