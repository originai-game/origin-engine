import { file } from "@origingame/engine/author";

// A dead limb off a beech, lying: its stem runs along the ground and forks as it grew.
export default file.model({ kind: "geometry", desc: { options: { lods: [1, 0.4, 0.12] }, items: [
  { name: "fallen-branch", input: { kind: "plant", desc: {
    seed: 3, growth: "deciduous", levels: 2,
    path: [[-0.8, 0.03, 0], [-0.45, 0.035, 0.05], [-0.1, 0.05, 0.02], [0.25, 0.045, -0.06], [0.6, 0.03, -0.03], [0.9, 0.02, 0.06]],
    bark: { color: [0.1, 0.095, 0.08], pattern: "furrowed", roughness: 0.95 },
    trunk: { length: 1.7, radius: 0.028, segments: 6, taper: 0.7, children: 7 },
    branch1: { length: 0.5, radius: 0.5, sections: 5, segments: 4, taper: 0.7, gnarliness: 0.3, children: 4, angle: 42, start: 0.25 },
    branch2: { length: 0.22, radius: 0.5, sections: 3, segments: 3, taper: 0.7, gnarliness: 0.3, angle: 45, start: 0.2 },
    force: [0, -1, 0, 0.03],
  } } },
] } });
