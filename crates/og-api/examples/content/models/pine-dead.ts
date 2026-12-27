import { file } from "@origingame/engine/author";

// A pine dead on its feet: its needles gone, limbs broken, its top snapped.
// A wood lays it down as its fallen trunk too. Two of them do: the dead are few.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "pine-dead", input: { kind: "plant", desc: {
    kind: "pine", seed: 5, stand: 6, variants: 2,
    loss: { dead: 1, broken: 0.4, top: 0.25 },
  } } },
] } });
