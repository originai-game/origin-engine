// What the night's work stands at: read by the screens, the wreck and the test.
import { bool, defineComponent, defineResource, f32, str, u32 } from "@origingame/engine";

export type Phase = "out" | "rescue" | "home" | "over";

export const Mission = defineResource("Mission", {
  phase: str(8, "out"),
  /** Seconds since the start, and how long those in the water still have. */
  clock: f32(0),
  cold: f32(0),
  /** The rescue boat's hull, 0 to 100. */
  hull: f32(100),
  aboard: u32(0),
  /** How far the nearest survivor is hauled in, 0 to 1. */
  haul: f32(0),
  /** Someone is within reach of the crew, but she moves too fast. */
  tooFast: bool(false),
  /** The container on the wreck has broken loose. */
  unlashed: bool(false),
  warned: bool(false),
  founders: bool(false),
  /** Lightning has shown her up close. */
  shown: bool(false),
  /** How long she has lain on her side. */
  over: f32(0),
  /** The radio's line (game.radio.<radio>), and until when it stands. */
  radio: str(16, ""),
  radioUntil: f32(0),
  /** Why the night ended (game.end.<ending>). */
  ending: str(16, ""),
});

export const Survivor = defineComponent("Survivor", {
  index: u32(0),
  /** 0 in the water, 1 coming over the rail, 2 aboard. */
  state: u32(0),
  haul: f32(0),
  since: f32(0),
});
