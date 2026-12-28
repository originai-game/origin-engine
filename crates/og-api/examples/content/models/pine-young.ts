import { file } from "@origingame/engine/author";

// The same pine in its first years, 4.6 m tall and written at its own size
// (the wood's form says so: `size`), so its needles are as long as a grown
// tree's: open whorls to a pointed top, boughs down to the ground.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "pine-young", input: { kind: "plant", desc: {
    kind: "pine", seed: 8,
    trunk: { length: 4.6, radius: 0.06, children: 80 },
    branch1: { length: 1.35, children: 12, angle: 72, start: 0.02 },
    branch2: { length: 0.4, children: 0 },
    leaves: { size: 0.2, count: 9 },
    crown: { competition: 0.05 }, veteran: { rounding: 0 },
  } } },
] } });
