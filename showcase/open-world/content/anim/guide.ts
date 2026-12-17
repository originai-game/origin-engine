import { file, ref } from "@origingame/engine/author";

const source = ref("base/models/guide");
const clips = [
  "Idle_Loop", "Walk_Loop", "Jog_Fwd_Loop", "Sprint_Loop",
  "Jump_Start", "Jump_Loop", "Jump_Land", "Swim_Idle_Loop", "Swim_Fwd_Loop",
];

export default file.animgraph({
  bindings: clips.map((clip) => ({ name: clip, source, clip })),
  params: ["speed", "mode", "vertical"],
  motions: {
    idle: { kind: "clip", clip: "Idle_Loop" },
    // Controller speed divided by the magnitude of Cook's median lowToeMotion (m/s).
    walk: { kind: "clip", clip: "Walk_Loop", speed: 1.45 / 1.05 },
    run: { kind: "clip", clip: "Jog_Fwd_Loop", speed: 5.5 / 6.21 },
    sprint: { kind: "clip", clip: "Sprint_Loop", speed: 9.2 / 9.44 },
    ground: { kind: "blend1d", param: "speed", children: [
      { motion: "idle", threshold: 0 }, { motion: "walk", threshold: 1.45 },
      { motion: "run", threshold: 5.5 }, { motion: "sprint", threshold: 9.2 },
    ] },
    takeoff: { kind: "clip", clip: "Jump_Start", looping: false, speed: 1.6 },
    apex: { kind: "clip", clip: "Jump_Loop" },
    // Ease the legs back under the hips as the controller accelerates down.
    jump: { kind: "blend1d", param: "vertical", children: [
      { motion: "idle", threshold: -11 }, { motion: "apex", threshold: 0 },
    ] },
    land: { kind: "clip", clip: "Jump_Land", looping: false, speed: 1.4 },
    tread: { kind: "clip", clip: "Swim_Idle_Loop" },
    stroke: { kind: "clip", clip: "Swim_Fwd_Loop" },
    water: { kind: "blend1d", param: "speed", children: [
      { motion: "tread", threshold: 0 }, { motion: "stroke", threshold: 1.5 },
    ] },
  },
  layers: [{
    name: "body", entry: "ground",
    states: ["ground", "takeoff", "jump", "land", "water"].map((motion) => ({ name: motion, motion, gait: motion === "ground" })),
    transitions: [
      { to: "water", conditions: [{ param: "mode", op: "eq", value: 2 }], fade: 0.24 },
      { from: "ground", to: "jump", conditions: [{ param: "mode", op: "eq", value: 1 }, { param: "vertical", op: "le", value: 0 }], fade: 0.18 },
      { from: "ground", to: "takeoff", conditions: [{ param: "mode", op: "eq", value: 1 }], fade: 0.11 },
      { from: "takeoff", to: "jump", conditions: [{ param: "mode", op: "eq", value: 1 }, { param: "vertical", op: "lt", value: 2 }], fade: 0.22 },
      { from: "water", to: "jump", conditions: [{ param: "mode", op: "eq", value: 1 }], fade: 0.12 },
      { from: "land", to: "takeoff", conditions: [{ param: "mode", op: "eq", value: 1 }], fade: 0.08 },
      { from: "jump", to: "land", conditions: [{ param: "mode", op: "eq", value: 0 }, { param: "speed", op: "lt", value: 1.45 }], fade: 0.14, inertialize: true },
      { from: "land", to: "ground", exit: 0.65, fade: 0.14 },
      { from: "land", to: "ground", conditions: [{ param: "speed", op: "gt", value: 1.45 }], fade: 0.1 },
      ...["takeoff", "jump", "water"].map((from) => ({ from, to: "ground", conditions: [{ param: "mode", op: "eq" as const, value: 0 }], fade: 0.16, inertialize: from === "jump" })),
    ],
  }],
});
