import { file } from "@origingame/engine/author";

// A fern of the shade under the trees; three unlike ones.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "fern", input: { kind: "plant", desc: { kind: "fern", seed: 2 } } },
] } });
