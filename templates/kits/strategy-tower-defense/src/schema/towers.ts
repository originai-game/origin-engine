import { defineComponent, f32, str, TableRow, u32 } from "@origingame/engine/schema";

export const TowerRow = defineComponent("TowerRow", {
  nameKey: str(48),
  descKey: str(64),
  kind: str(16),
  glyph: str(24),
  tier: u32(1),
  cost: u32(50),
  sellRefund: u32(30),
  damage: f32(2),
  range: f32(6.5),
  fireTicks: u32(24),
  projectileSpeed: f32(22),
  splashRadius: f32(0),
  slowFactor: f32(0),
  slowTicks: u32(0),
  upgradeRow: TableRow(),
});
