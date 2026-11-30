import { bool, defineComponent, f32, str, u32 } from "@origingame/engine/schema";

export const WeaponRow = defineComponent("WeaponRow", {
  nameKey: str(48),
  mode: str(16),
  damage: f32(1),
  fireTicks: u32(10),
  speed: f32(20),
  magazine: u32(24),
  reserve: u32(96),
  reloadTicks: u32(54),
  range: f32(26),
  hitscan: bool(false),
  recoil: f32(0.08),
});
