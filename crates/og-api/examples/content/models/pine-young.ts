import { file } from "@origingame/engine/author";

// The same pine in its first years, written as large as the grown one, for a
// wood's instances carry the scale: few whorls, boughs down to the ground and
// needles as long as a grown tree's once it is scaled to a third.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "pine-young", input: { kind: "plant", desc: {
    kind: "pine", seed: 8,
    trunk: { length: 13, radius: 0.22, children: 40 },
    leaves: { size: 1.5, count: 7 },
  } } },
] } });
