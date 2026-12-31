import { file, ref } from "@origingame/engine/author";

const warlord = ref("base/models/warlord");
const bind = (name: string, clip: string) => ({ name, source: warlord, clip });

// The Bellbreaker's body: his tread and his charge blended by ground speed
// (m/s; the clips were made for a man half his height), and the moves
// src/warlord.ts plays by `action` (0 locomotion, 1 sweep, 2 slam, 3 roar,
// 4 reeling, 5 his fall).
export default file.animgraph({
  bindings: [
    bind("stance", "Combat_Stance"),
    bind("walk", "Walk_Fight_Forward_inplace"),
    bind("run", "Jog_Fwd_Loop"),
    bind("sweep", "Attack"),
    bind("slam", "Heavy_Hammer_Swing"),
    bind("roar", "Zombie_Scream"),
    bind("reel", "Hit_Reaction"),
    bind("fall", "Death01"),
  ],
  params: ["speed", "action"],
  motions: {
    stance: { kind: "clip", clip: "stance", speed: 0.7 },
    walk: { kind: "clip", clip: "walk", speed: 1.5 },
    run: { kind: "clip", clip: "run", speed: 1.05 },
    move: {
      kind: "blend1d",
      param: "speed",
      children: [
        { motion: "stance", threshold: 0 },
        { motion: "walk", threshold: 3 },
        { motion: "run", threshold: 11 },
      ],
    },
    // The hammer's head comes round before him at 1.08 s of Attack and meets the ground at 1.68 s of
    // Heavy_Hammer_Swing: at these speeds, at 1.00 s and 1.50 s, where src/warlord.ts lands each.
    sweep: { kind: "clip", clip: "sweep", looping: false, speed: 1.08 },
    slam: { kind: "clip", clip: "slam", looping: false, speed: 1.12 },
    roar: { kind: "clip", clip: "roar", looping: false },
    reel: { kind: "clip", clip: "reel", looping: false, speed: 0.7 },
    fall: { kind: "clip", clip: "fall", looping: false, speed: 0.7 },
  },
  layers: [
    {
      name: "body",
      entry: "move",
      states: [
        { name: "move", motion: "move", gait: true },
        { name: "sweep", motion: "sweep" },
        { name: "slam", motion: "slam" },
        { name: "roar", motion: "roar" },
        { name: "reel", motion: "reel" },
        { name: "fall", motion: "fall" },
      ],
      transitions: ([["sweep", 1, 0.18], ["slam", 2, 0.18], ["roar", 3, 0.25], ["reel", 4, 0.1], ["fall", 5, 0.15], ["move", 0, 0.35]] as const)
        .map(([to, value, fade]) => ({ to, conditions: [{ param: "action", op: "eq" as const, value }], fade })),
    },
  ],
});
