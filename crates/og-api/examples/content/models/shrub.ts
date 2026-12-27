import { file } from "@origingame/engine/author";

// A bush of the wood's floor and its edges; three unlike ones.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "shrub", input: { kind: "plant", desc: { kind: "shrub", seed: 6 } } },
] } });
