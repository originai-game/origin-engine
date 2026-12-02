import { defineComponent, f32, str, u32 } from "@origingame/engine/schema";

export const RelicRow = defineComponent("RelicRow", {
  nameKey: str(48),
  buffKey: str(48),
  icon: str(24),
  rarity: str(16),
  maxStack: u32(8),
  points: u32(150),
  speedBonus: f32(0),
  staminaRegenBonus: f32(0),
  maxHealthBonus: u32(0),
  pulseRangeBonus: f32(0),
  pulseDamageBonus: u32(0),
});
