import { file, ref } from "@origingame/engine/author";

const source = ref("base/models/explorer");
const clips = ["Idle", "Walk", "Run", "Lean_Forward_Sprint", "Jump_Run", "Swim_Idle", "Swim_Forward"];

export default file.animgraph({
  bindings: clips.map((clip) => ({ name: clip, source, clip })),
  params: ["speed", "mode"],
  motions: {
    idle: { kind: "clip", clip: "Idle" },
    walk: { kind: "clip", clip: "Walk" },
    // Median planted-toe speeds on this rig, in metres per second.
    run: { kind: "clip", clip: "Run", speed: 5.5 / 4.91 },
    sprint: { kind: "clip", clip: "Lean_Forward_Sprint", speed: 9.2 / 4.23 },
    ground: { kind: "blend1d", param: "speed", children: [
      { motion: "idle", threshold: 0 }, { motion: "walk", threshold: 1.45 },
      { motion: "run", threshold: 5.5 }, { motion: "sprint", threshold: 9.2 },
    ] },
    jump: { kind: "clip", clip: "Jump_Run", looping: false, speed: 1.5 },
    tread: { kind: "clip", clip: "Swim_Idle" },
    stroke: { kind: "clip", clip: "Swim_Forward" },
    water: { kind: "blend1d", param: "speed", children: [
      { motion: "tread", threshold: 0 }, { motion: "stroke", threshold: 1.5 },
    ] },
  },
  layers: [{
    name: "body", entry: "ground",
    states: ["ground", "jump", "water"].map((motion) => ({ name: motion, motion })),
    transitions: [
      { to: "ground", conditions: [{ param: "mode", op: "eq", value: 0 }], fade: 0.16 },
      { to: "jump", conditions: [{ param: "mode", op: "eq", value: 1 }], fade: 0.08 },
      { to: "water", conditions: [{ param: "mode", op: "eq", value: 2 }], fade: 0.24 },
    ],
  }],
});
