import { defineComponent, f32, str, u32 } from "@origingame/engine/schema";

export const GemRow = defineComponent("GemRow", {
  nameKey: str(48),
  prefab: str(48),
  shape: str(24),
  baseScore: u32(50),
  specialKind: str(16),
  specialBonus: u32(150),
  colorR: f32(1),
  colorG: f32(1),
  colorB: f32(1),
});
