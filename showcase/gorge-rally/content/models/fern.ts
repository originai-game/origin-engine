import { file } from "@origingame/engine/author";

// A fern of the wood floor.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.45, 0.18, 0.06] }, items: [
  { name: "fern", input: { kind: "plant", desc: { kind: "fern", seed: 3 } } },
] } });
