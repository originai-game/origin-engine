import { bool, defineComponent, f32, str, u32 } from "@origingame/engine/schema";

export const WaveRow = defineComponent("WaveRow", {
  nameKey: str(48),
  wave: u32(1),
  runners: u32(0),
  soldiers: u32(3),
  tanks: u32(0),
  hasBoss: bool(false),
  hpScale: f32(1.0),
  speedScale: f32(1.0),
  bountyBonus: u32(0),
  spawnIntervalTicks: u32(38),
});
