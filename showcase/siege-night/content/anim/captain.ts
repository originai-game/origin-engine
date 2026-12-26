import { file, ref } from "@origingame/engine/author";
import { ROLL_TICKS } from "../../lib/moves.ts";

const captain = ref("base/models/captain");
const bind = (name: string, clip: string) => ({ name, source: captain, clip });

// The captain's body: locomotion blended by ground speed (m/s), and the moves
// the game plays by `action` (0 locomotion, 1 slash, 2 backslash, 3 charged
// slash, 4 roll, 5 flinch, 6 the guarded walk, 7 Cinderfall: the charged slash
// at the pace src/ultimate.ts gives his time group, 8 the signal to the
// trebuchet, 9 his fall). Each strike's clip speed puts the blade's pass
// across the front inside the move's active window (lib/moves.ts). The guard
// is a layer over the spine and arms, weighted by `guard`.
export default file.animgraph({
  bindings: [
    bind("stance", "Combat_Stance"),
    bind("walk", "Walk_Fight_Forward"),
    bind("run", "Run_02"),
    bind("slash", "Right_Hand_Sword_Slash"),
    bind("backslash", "Left_Slash"),
    bind("charged", "Charged_Slash"),
    bind("roll", "Roll_Dodge"),
    bind("flinch", "Hit_Reaction"),
    bind("parry", "Sword_Parry"),
    bind("hold", "Sword_Guard"),
    bind("signal", "Spell_Simple_Shoot"),
    bind("fall", "Death01"),
  ],
  params: ["speed", "action", "guard"],
  motions: {
    stance: { kind: "clip", clip: "stance" },
    walk: { kind: "clip", clip: "walk", speed: 1.25 / 0.94 },
    run: { kind: "clip", clip: "run", speed: 3.75 / 4.81 },
    fullRun: { kind: "clip", clip: "run", speed: 5.6 / 4.81 },
    move: {
      kind: "blend1d",
      param: "speed",
      children: [
        { motion: "stance", threshold: 0 },
        { motion: "walk", threshold: 1.25 },
        { motion: "run", threshold: 3.75 },
        { motion: "fullRun", threshold: 5.6 },
      ],
    },
    slash: { kind: "clip", clip: "slash", looping: false, speed: 1.45 },
    backslash: { kind: "clip", clip: "backslash", looping: false, speed: 1.6 },
    charged: { kind: "clip", clip: "charged", looping: false, speed: 1.5 },
    roll: { kind: "clip", clip: "roll", looping: false },
    flinch: { kind: "clip", clip: "flinch", looping: false, speed: 1.4 },
    guard: { kind: "clip", clip: "walk", speed: 1.8 / 0.94 },
    parry: { kind: "clip", clip: "parry", looping: false },
    hold: { kind: "clip", clip: "hold" },
    signal: { kind: "clip", clip: "signal", looping: false },
    fall: { kind: "clip", clip: "fall", looping: false },
  },
  layers: [
    {
      name: "body",
      entry: "move",
      states: [
        { name: "move", motion: "move", sync: "stride", gait: true },
        { name: "slash", motion: "slash" },
        { name: "backslash", motion: "backslash" },
        { name: "charged", motion: "charged" },
        { name: "ultimate", motion: "charged" },
        { name: "roll", motion: "roll", duration: ROLL_TICKS / 60 },
        { name: "flinch", motion: "flinch" },
        { name: "guard", motion: "guard", sync: "stride" },
        { name: "signal", motion: "signal" },
        { name: "fall", motion: "fall" },
      ],
      transitions: [
        { from: "guard", to: "move", conditions: [{ param: "action", op: "eq", value: 0 }], fade: 0.6 },
        ...([["guard", 6, 0.6], ["slash", 1, 0.08], ["backslash", 2, 0.1], ["charged", 3, 0.1], ["ultimate", 7, 0.1], ["roll", 4, 0.06], ["flinch", 5, 0.05], ["signal", 8, 0.12], ["fall", 9, 0.12], ["move", 0, 0.22]] as const)
          .map(([to, value, fade]) => ({ to, conditions: [{ param: "action", op: "eq" as const, value }], fade })),
      ],
    },
    {
      name: "guard",
      weightParam: "guard",
      mask: { Spine: 1 },
      entry: "rest",
      states: [
        { name: "rest", motion: "stance" },
        { name: "parry", motion: "parry" },
        { name: "hold", motion: "hold" },
      ],
      transitions: [
        { from: "rest", to: "parry", conditions: [{ param: "guard", op: "gt", value: 0 }], fade: 0 },
        { from: "parry", to: "hold", exit: 0.95, fade: 0.05 },
        { to: "rest", conditions: [{ param: "guard", op: "le", value: 0 }], fade: 0 },
      ],
    },
  ],
});
