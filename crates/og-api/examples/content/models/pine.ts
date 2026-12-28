import { file } from "@origingame/engine/author";

// A pine that grew up among others, from numbers and a seed: trunk, boughs,
// needles and bark. It cooks to four unlike pines (`variants` says another
// number), and a scatter stands each where it would have grown.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "pine", input: { kind: "plant", desc: { kind: "pine", seed: 3, stand: 6, branch1: { children: 10 } } } },
] } });
