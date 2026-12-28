import { file } from "@origingame/engine/author";

// A bush of the wood and its edges.
export default file.model({ kind: "geometry", desc: { options: { impostor: false }, items: [
  { name: "shrub", input: { kind: "plant", desc: { kind: "shrub", seed: 6 } } },
] } });
