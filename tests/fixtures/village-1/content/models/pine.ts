import { file } from "@origingame/engine/author";

// A Masson pine that grew up among others, bare below, broad above.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "pine", input: { kind: "plant", desc: { kind: "pine", seed: 3, stand: 6, branch1: { children: 10 } } } },
] } });
