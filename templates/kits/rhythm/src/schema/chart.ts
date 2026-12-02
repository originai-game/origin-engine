import { defineComponent, f32, u32 } from "@origingame/engine/schema";

export const ChartNoteRow = defineComponent("ChartNoteRow", {
  tick: u32(0),
  lane: u32(0),
  kind: u32(0),
  durationTicks: u32(0),
  beat: f32(0),
});
