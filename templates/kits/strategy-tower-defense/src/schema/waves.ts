import { bool, defineComponent, f32, str, u32 } from "@origingame/engine/schema";

export const WaveRow = defineComponent("WaveRow", {
  nameKey: str(48),
  enemyKey: str(48),
  wave: u32(1),
  count: u32(4),
  hp: f32(6),
  speed: f32(2.8),
  bounty: u32(18),
  baseDamage: f32(2),
  spawnIntervalTicks: u32(42),
  boss: bool(false),
});
