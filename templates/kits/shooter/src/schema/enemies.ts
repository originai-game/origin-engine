import { defineComponent, f32, str, u32 } from "@origingame/engine/schema";

export const EnemyRow = defineComponent("EnemyRow", {
  nameKey: str(48),
  health: f32(2),
  speed: f32(2.3),
  fireCooldown: u32(88),
  shotSpeed: f32(11),
  shotCount: u32(1),
  spreadRad: f32(0),
  points: u32(100),
});
