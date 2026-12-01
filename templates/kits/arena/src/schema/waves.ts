import { defineComponent, f32, str, u32 } from "@origingame/engine/schema";

export const WaveRow = defineComponent("WaveRow", {
  nameKey: str(48),
  wave: u32(1),
  count: u32(2),
  hp: u32(3),
  speed: f32(2.3),
  damage: f32(1),
  telegraphTicks: u32(28),
  attackRange: f32(1.45),
  scoreBonus: u32(150),
});
