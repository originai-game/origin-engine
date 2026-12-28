import { file } from "@origingame/engine/author";

// A birch of the river bank and the wood's edge, just turning.
export default file.model({ kind: "geometry", desc: { options: { impostor: true }, items: [
  { name: "birch", input: { kind: "plant", desc: { kind: "birch", seed: 4, variants: 3, stand: 5, moss: 0.2, roots: { count: 5, reach: 0.9, bare: 0.4 } } } },
] } });
