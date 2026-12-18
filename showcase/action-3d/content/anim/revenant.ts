import { file, ref } from "@origingame/engine/author";

const revenant = ref("base/models/revenant");
const bind = (name: string, clip: string) => ({ name, source: revenant, clip });

// A revenant's body: its shamble blended by ground speed (m/s), and the
// moves the game plays by `action` (0 locomotion, 1 cleave, 2 overhead,
// 3 flinch, 4 stagger, 5 scream).
export default file.animgraph({
  bindings: [
    bind("stance", "Combat_Stance"),
    bind("walk", "Walk_Fight_Forward_inplace"),
    bind("cleave", "Attack"),
    bind("overhead", "Heavy_Hammer_Swing"),
    bind("flinch", "Hit_Reaction"),
    bind("stagger", "Hit_Reaction_1"),
    bind("scream", "Zombie_Scream"),
  ],
  params: ["speed", "action"],
  motions: {
    stance: { kind: "clip", clip: "stance" },
    walk: { kind: "clip", clip: "walk", speed: 2.4 / 0.95 },
    move: {
      kind: "blend1d",
      param: "speed",
      children: [
        { motion: "stance", threshold: 0 },
        { motion: "walk", threshold: 2.4 },
      ],
    },
    // The axe falls at 1.00-1.11 s of Attack and swings through at 1.43-1.65 s of Heavy_Hammer_Swing:
    // these speeds start each fall as its move's startup (lib/moves.ts) ends.
    cleave: { kind: "clip", clip: "cleave", looping: false, speed: 1.5 },
    overhead: { kind: "clip", clip: "overhead", looping: false, speed: 1.43 },
    flinch: { kind: "clip", clip: "flinch", looping: false, speed: 1.5 },
    stagger: { kind: "clip", clip: "stagger", looping: false, speed: 1.3 },
    scream: { kind: "clip", clip: "scream", looping: false, speed: 1.2 },
  },
  layers: [
    {
      name: "body",
      entry: "move",
      states: [
        { name: "move", motion: "move", gait: true },
        { name: "cleave", motion: "cleave" },
        { name: "overhead", motion: "overhead" },
        { name: "flinch", motion: "flinch" },
        { name: "stagger", motion: "stagger" },
        { name: "scream", motion: "scream" },
      ],
      transitions: [
        { to: "cleave", conditions: [{ param: "action", op: "eq", value: 1 }], fade: 0.15 },
        { to: "overhead", conditions: [{ param: "action", op: "eq", value: 2 }], fade: 0.15 },
        { to: "flinch", conditions: [{ param: "action", op: "eq", value: 3 }], fade: 0.05 },
        { to: "stagger", conditions: [{ param: "action", op: "eq", value: 4 }], fade: 0.05 },
        { to: "scream", conditions: [{ param: "action", op: "eq", value: 5 }], fade: 0.2 },
        { to: "move", conditions: [{ param: "action", op: "eq", value: 0 }], fade: 0.3 },
      ],
    },
  ],
});
