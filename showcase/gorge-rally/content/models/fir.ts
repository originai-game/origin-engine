import { file } from "@origingame/engine/author";

// A mountain fir.
export default file.model({ kind: "geometry", desc: { options: { impostor: true, lods: [1, 0.45, 0.18, 0.06] }, items: [
  { name: "fir", input: { kind: "plant", desc: { kind: "fir", seed: 7, trunk: { length: 13, radius: 0.24 } } } },
] } });
