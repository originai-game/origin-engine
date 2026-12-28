import { file } from "@origingame/engine/author";

// Moso bamboo, tall and arching at the tip.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "bamboo", input: { kind: "plant", desc: { kind: "bamboo", seed: 6, variants: 4 } } },
] } });
