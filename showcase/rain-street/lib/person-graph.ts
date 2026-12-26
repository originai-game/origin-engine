import { ref } from "@origingame/engine/author";

/** The street's people: a walk and a run blended by ground speed (m/s), and, standing, `talk` (1 while they speak). */
export function person(model: string) {
  const bind = (name: string, clip: string) => ({ name, source: ref(model), clip });
  return {
    bindings: [bind("idle", "Stand"), bind("talk", "Speak"), bind("walk", "Walk_Loop"), bind("run", "Jog_Fwd_Loop"), bind("use", "Interact")],
    params: ["speed", "talk", "use"],
    motions: {
      idle: { kind: "clip", clip: "idle" },
      talk: { kind: "clip", clip: "talk" },
      walk: { kind: "clip", clip: "walk" },
      run: { kind: "clip", clip: "run" },
      use: { kind: "clip", clip: "use", looping: false, speed: 1.4 },
      move: { kind: "blend1d", param: "speed", children: [{ motion: "idle", threshold: 0 }, { motion: "walk", threshold: 1.5 }, { motion: "run", threshold: 3.6 }] },
    },
    layers: [{
      name: "body",
      entry: "move",
      states: [{ name: "move", motion: "move", sync: "stride", gait: true }, { name: "talk", motion: "talk" }, { name: "use", motion: "use" }],
      transitions: [
        { from: "move", to: "talk", conditions: [{ param: "talk", op: "eq", value: 1 }], fade: 0.35 },
        { from: "talk", to: "move", conditions: [{ param: "talk", op: "eq", value: 0 }], fade: 0.35 },
        { to: "use", conditions: [{ param: "use", op: "eq", value: 1 }], fade: 0.12 },
        { from: "use", to: "move", exit: 0.85, fade: 0.25 },
      ],
    }],
  } as const;
}
