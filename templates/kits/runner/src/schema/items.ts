import { defineComponent, u32 } from "@origingame/engine/schema";

export const RunnerItemRow = defineComponent("RunnerItemRow", {
  maxStack: u32(99),
  score: u32(100),
  boostRefill: u32(0),
  shieldTicks: u32(0),
  magnetTicks: u32(0),
});
