import { file, ref } from "@origingame/engine/author";
import { HEAVE, SHIELD, SHOVE, SIGNAL_TICKS, THROW } from "../../lib/moves.ts";

const captain = ref("base/models/captain");
const bind = (name: string, clip: string) => ({ name, source: captain, clip });
/** Seconds of a clip shown over `ticks`. */
const over = (seconds: number, ticks: number) => seconds / (ticks / 60);

// The captain's body: his gait by ground speed (m/s), and the moves
// src/captain.ts plays by `action` (its Act). While he walks two layers have
// his arms: `carry` holds the torch out in his right hand and the pavise at
// his left side, and `set` puts his whole trunk behind the shield. Each
// move's clip is paced so that the shield, or the pot, goes when lib/moves.ts says.
export default file.animgraph({
  bindings: [
    bind("stance", "Idle_Loop"),
    bind("walk", "Walk_Loop"),
    bind("run", "Jog_Fwd_Loop"),
    bind("torch", "Idle_Torch_Loop"),
    bind("guard", "Idle_Shield_Loop"),
    bind("shove", "Shield_OneShot"),
    bind("sprint", "Sprint_Loop"),
    bind("dash", "Shield_Dash"),
    bind("throw", "OverhandThrow"),
    bind("signal", "Spell_Simple_Shoot"),
    bind("flinch", "Hit_Chest"),
    bind("broken", "Idle_Shield_Break"),
    bind("call", "Idle_Rail_Call"),
    bind("fall", "Death01"),
  ],
  params: ["speed", "action", "carry", "set"],
  motions: {
    stance: { kind: "clip", clip: "stance" },
    walk: { kind: "clip", clip: "walk" },
    run: { kind: "clip", clip: "run" },
    fullRun: { kind: "clip", clip: "run", speed: 5.4 / 4.4 },
    move: {
      kind: "blend1d",
      param: "speed",
      children: [
        { motion: "stance", threshold: 0 },
        { motion: "walk", threshold: 1.6 },
        { motion: "run", threshold: 4.4 },
        { motion: "fullRun", threshold: 5.4 },
      ],
    },
    torch: { kind: "clip", clip: "torch" },
    guard: { kind: "clip", clip: "guard" },
    shove: { kind: "clip", clip: "shove", looping: false, speed: over(0.83, SHOVE.end) },
    heave: { kind: "clip", clip: "dash", looping: false, speed: over(0.7, HEAVE.end) },
    // He runs, his trunk behind the shield (`set`).
    dash: { kind: "clip", clip: "sprint", speed: 1.35 },
    throw: { kind: "clip", clip: "throw", looping: false, speed: over(0.33, THROW.release) },
    signal: { kind: "clip", clip: "signal", looping: false, speed: over(0.5, SIGNAL_TICKS) },
    flinch: { kind: "clip", clip: "flinch", looping: false },
    broken: { kind: "clip", clip: "broken", looping: false, speed: over(1.07, SHIELD.broken) },
    call: { kind: "clip", clip: "call", looping: false, speed: 1.4 },
    fall: { kind: "clip", clip: "fall", looping: false },
  },
  layers: [
    {
      name: "body",
      entry: "move",
      states: [
        { name: "move", motion: "move", sync: "stride", gait: true },
        { name: "shove", motion: "shove" },
        { name: "heave", motion: "heave" },
        { name: "dash", motion: "dash" },
        { name: "throw", motion: "throw" },
        { name: "signal", motion: "signal" },
        { name: "flinch", motion: "flinch" },
        { name: "broken", motion: "broken" },
        { name: "call", motion: "call" },
        { name: "fall", motion: "fall" },
      ],
      transitions: ([["move", 0, 0.2], ["shove", 2, 0.06], ["heave", 3, 0.05], ["dash", 4, 0.06], ["throw", 5, 0.08], ["signal", 6, 0.12], ["flinch", 7, 0.05], ["broken", 8, 0.05], ["call", 9, 0.2], ["fall", 10, 0.12]] as const)
        .map(([to, value, fade]) => ({ to, conditions: [{ param: "action", op: "eq" as const, value }], fade })),
    },
    { name: "torch", weightParam: "carry", mask: { RightShoulder: 1 }, entry: "hold", states: [{ name: "hold", motion: "torch" }], transitions: [] },
    { name: "guard", weightParam: "set", mask: { Spine: 1 }, entry: "hold", states: [{ name: "hold", motion: "guard" }], transitions: [] },
  ],
});
