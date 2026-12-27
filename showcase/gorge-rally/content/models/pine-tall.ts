import { file } from "@origingame/engine/author";

// A tall pine with a fuller crown.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.45, 0.18, 0.06] }, items: [
  { name: "pine-tall", input: { kind: "plant", desc: { kind: "pine", seed: 29, stand: 9, trunk: { length: 13, radius: 0.26 } } } },
] } });
