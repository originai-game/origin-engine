import { file, ref } from "@origingame/engine/author";

const commando = ref("base/models/commando");
const bind = (name: string, clip: string) => ({ name, source: commando, clip });

// The squad's body: stance, walk and run blended by ground speed (m/s). Each
// threshold is the speed its clip's planted foot travels at, so the feet keep
// the ground: the walk strides 0.75 m/s and the run 4.66 m/s as authored.
export default file.animgraph({
  bindings: [bind("stance", "Combat_Stance"), bind("walk", "Walk_Fight_Forward"), bind("run", "Run_02")],
  params: ["speed"],
  motions: {
    stance: { kind: "clip", clip: "stance" },
    walk: { kind: "clip", clip: "walk", speed: 1.6 },
    run: { kind: "clip", clip: "run", speed: 0.8 },
    move: {
      kind: "blend1d",
      param: "speed",
      children: [
        { motion: "stance", threshold: 0 },
        { motion: "walk", threshold: 1.2 },
        { motion: "run", threshold: 3.7 },
      ],
    },
  },
  layers: [{ name: "body", entry: "move", states: [{ name: "move", motion: "move", gait: true }], transitions: [] }],
});
