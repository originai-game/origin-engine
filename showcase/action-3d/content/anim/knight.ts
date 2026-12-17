import { file, ref } from "@origingame/engine/author";
import { MOVES, ROLL_TICKS, seconds } from "../../lib/moves.ts";

const knight = ref("base/models/knight");
const bind = (name: string, clip: string) => ({ name, source: knight, clip });

// The knight's body: locomotion blended by ground speed (m/s), and the moves
// the game plays by `action` (0 locomotion, 1 slash, 2 backslash, 3 charged
// slash, 4 roll, 5 flinch, 6 the guarded walk). Durations follow the 60 Hz
// move windows; a combo can still interrupt recovery.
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
  ],
  params: ["speed", "action"],
  motions: {
    stance: { kind: "clip", clip: "stance" },
    // Mean of the two planted toes' median backward speeds within 3 cm of contact.
    walk: { kind: "clip", clip: "walk", speed: 1.25 / 0.94 },
    run: { kind: "clip", clip: "run", speed: 3.75 / 4.81 },
    fullRun: { kind: "clip", clip: "run", speed: 5 / 4.81 },
    move: {
      kind: "blend1d",
      param: "speed",
      children: [
        { motion: "stance", threshold: 0 },
        { motion: "walk", threshold: 1.25 },
        { motion: "run", threshold: 3.75 },
        { motion: "fullRun", threshold: 5 },
      ],
    },
    slash: { kind: "clip", clip: "slash", looping: false },
    backslash: { kind: "clip", clip: "backslash", looping: false },
    charged: { kind: "clip", clip: "charged", looping: false },
    roll: { kind: "clip", clip: "roll", looping: false },
    flinch: { kind: "clip", clip: "flinch", looping: false, speed: 1.4 },
    guard: { kind: "clip", clip: "walk", speed: 1.8 / 0.94 },
  },
  layers: [
    {
      name: "body",
      entry: "move",
      states: [
        { name: "move", motion: "move", sync: "stride", gait: true },
        { name: "slash", motion: "slash", duration: seconds(MOVES.slash) },
        { name: "backslash", motion: "backslash", duration: seconds(MOVES.backslash) },
        { name: "charged", motion: "charged", duration: seconds(MOVES.heavy) },
        { name: "roll", motion: "roll", duration: ROLL_TICKS / 60 },
        { name: "flinch", motion: "flinch" },
        { name: "guard", motion: "guard", sync: "stride" },
      ],
      transitions: [
        { from: "guard", to: "move", conditions: [{ param: "action", op: "eq", value: 0 }], fade: 0.6 },
        { to: "guard", conditions: [{ param: "action", op: "eq", value: 6 }], fade: 0.6 },
        { to: "slash", conditions: [{ param: "action", op: "eq", value: 1 }], fade: 0.08 },
        { to: "backslash", conditions: [{ param: "action", op: "eq", value: 2 }], fade: 0.1 },
        { to: "charged", conditions: [{ param: "action", op: "eq", value: 3 }], fade: 0.1 },
        { to: "roll", conditions: [{ param: "action", op: "eq", value: 4 }], fade: 0.06 },
        { to: "flinch", conditions: [{ param: "action", op: "eq", value: 5 }], fade: 0.05 },
        { to: "move", conditions: [{ param: "action", op: "eq", value: 0 }], fade: 0.22 },
      ],
    },
  ],
});
